//! Chapter download engine.
//!
//! A small but real queue: one dispatcher thread, a bounded number of active
//! chapter jobs and a bounded number of page workers per job. Jobs can be
//! paused, resumed (which also retries failed jobs) and removed. Downloaded
//! pages are numbered image files plus a `chapter.json` manifest; the comic
//! directory keeps a `comic.json` manifest that the future library view scans.
//!
//! The engine deliberately reuses [`crate::page_cache`], so a page already
//! fetched while reading is not downloaded twice.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::jm::JmClient;
use crate::{JmError, page_cache, storage};

const DEFAULT_ACTIVE_CHAPTERS: usize = 2;
const DEFAULT_PAGE_WORKERS: usize = 4;
const COMIC_MANIFEST: &str = "comic.json";
const CHAPTER_MANIFEST: &str = "chapter.json";
const MANIFEST_VERSION: u32 = 1;
const MAX_ERROR_CHARS: usize = 600;
const PAUSE_POLL_INTERVAL: Duration = Duration::from_millis(120);

static MANIFEST_LOCK: Mutex<()> = Mutex::new(());
static MANAGER: OnceLock<DownloadManager> = OnceLock::new();

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Lifecycle of one chapter download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    Queued,
    Running,
    Paused,
    Completed,
    Failed,
}

impl DownloadStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed)
    }
}

/// A chapter the caller wants to download.
#[derive(Debug, Clone)]
pub struct ChapterDownloadRequest {
    pub comic_id: i64,
    pub comic_name: String,
    pub cover_url: String,
    pub chapter_id: i64,
    pub chapter_title: String,
}

/// Flattened job snapshot used by the bridge and CLI.
#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub id: i64,
    pub comic_id: i64,
    pub comic_name: String,
    pub cover_url: String,
    pub chapter_id: i64,
    pub chapter_title: String,
    pub downloaded: u32,
    pub total: u32,
    pub status: DownloadStatus,
    pub error: String,
    pub output_dir: PathBuf,
    pub created_at: u64,
    pub updated_at: u64,
}

/// On-disk comic manifest (`<root>/<comic_id>/comic.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComicManifest {
    #[serde(default = "manifest_version")]
    pub version: u32,
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub chapters: Vec<ChapterManifestEntry>,
    #[serde(default)]
    pub updated_at: u64,
}

/// One chapter inside a comic manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterManifestEntry {
    pub id: i64,
    pub title: String,
    pub pages: u32,
    pub downloaded: u32,
    pub completed: bool,
    #[serde(default)]
    pub updated_at: u64,
}

/// On-disk chapter manifest (`<root>/<comic_id>/<chapter_id>/chapter.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterManifest {
    #[serde(default = "manifest_version")]
    pub version: u32,
    pub comic_id: i64,
    pub chapter_id: i64,
    pub title: String,
    pub pages: u32,
    pub downloaded: u32,
    pub completed: bool,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub updated_at: u64,
}

fn manifest_version() -> u32 {
    MANIFEST_VERSION
}

struct JobInner {
    info: Mutex<DownloadJob>,
    client: Arc<JmClient>,
    paused: AtomicBool,
    removed: AtomicBool,
    started: AtomicBool,
}

impl JobInner {
    fn update(&self, update: impl FnOnce(&mut DownloadJob)) {
        let mut info = lock(&self.info);
        update(&mut info);
        info.updated_at = now_unix();
    }

    fn snapshot(&self) -> DownloadJob {
        lock(&self.info).clone()
    }

    fn status(&self) -> DownloadStatus {
        lock(&self.info).status
    }

    fn is_removed(&self) -> bool {
        self.removed.load(Ordering::SeqCst)
    }

    fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }
}

struct ManagerInner {
    jobs: Mutex<Vec<Arc<JobInner>>>,
    queue: Mutex<VecDeque<i64>>,
    queue_cv: Condvar,
    active: Mutex<usize>,
    slot_cv: Condvar,
    next_id: AtomicI64,
    max_active: usize,
    page_workers: usize,
}

/// Download queue shared by the Flutter bridge and the CLI.
pub struct DownloadManager {
    inner: Arc<ManagerInner>,
}

impl DownloadManager {
    fn new() -> Self {
        let inner = Arc::new(ManagerInner {
            jobs: Mutex::new(Vec::new()),
            queue: Mutex::new(VecDeque::new()),
            queue_cv: Condvar::new(),
            active: Mutex::new(0),
            slot_cv: Condvar::new(),
            next_id: AtomicI64::new(1),
            max_active: DEFAULT_ACTIVE_CHAPTERS,
            page_workers: DEFAULT_PAGE_WORKERS,
        });

        let dispatcher = Arc::clone(&inner);
        let spawn = std::thread::Builder::new()
            .name("m18c-download-dispatcher".to_owned())
            .spawn(move || dispatch(dispatcher));
        if let Err(err) = spawn {
            tracing::error!(%err, "failed to start download dispatcher");
        }

        Self { inner }
    }

    /// Process-wide manager.
    #[must_use]
    pub fn global() -> &'static Self {
        MANAGER.get_or_init(Self::new)
    }

    /// Queue one chapter. Returns the existing job id when the same chapter is
    /// already queued or downloaded.
    pub fn enqueue(
        &self,
        client: Arc<JmClient>,
        request: ChapterDownloadRequest,
        root: Option<PathBuf>,
    ) -> Result<i64, JmError> {
        if let Some(existing) = self.find_by_chapter(request.comic_id, request.chapter_id) {
            return Ok(existing.snapshot().id);
        }

        let root = match root {
            Some(root) => root,
            None => downloads_root()?,
        };
        let chapter_dir = root
            .join(request.comic_id.to_string())
            .join(request.chapter_id.to_string());
        std::fs::create_dir_all(&chapter_dir).map_err(|err| JmError::Storage(err.to_string()))?;

        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let now = now_unix();
        let info = DownloadJob {
            id,
            comic_id: request.comic_id,
            comic_name: request.comic_name,
            cover_url: request.cover_url,
            chapter_id: request.chapter_id,
            chapter_title: request.chapter_title,
            downloaded: 0,
            total: 0,
            status: DownloadStatus::Queued,
            error: String::new(),
            output_dir: chapter_dir,
            created_at: now,
            updated_at: now,
        };
        let job = Arc::new(JobInner {
            info: Mutex::new(info),
            client,
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            started: AtomicBool::new(false),
        });

        lock(&self.inner.jobs).push(Arc::clone(&job));
        lock(&self.inner.queue).push_back(id);
        self.inner.queue_cv.notify_one();
        Ok(id)
    }

    /// All jobs in creation order.
    #[must_use]
    pub fn list(&self) -> Vec<DownloadJob> {
        lock(&self.inner.jobs)
            .iter()
            .map(|job| job.snapshot())
            .collect()
    }

    /// Snapshot one job.
    #[must_use]
    pub fn get(&self, id: i64) -> Option<DownloadJob> {
        self.find(id).map(|job| job.snapshot())
    }

    /// Pause a running or queued job.
    pub fn pause(&self, id: i64) -> bool {
        let Some(job) = self.find(id) else {
            return false;
        };
        if job.status().is_terminal() {
            return false;
        }

        job.paused.store(true, Ordering::SeqCst);
        if !job.started.load(Ordering::SeqCst) {
            lock(&self.inner.queue).retain(|queued| *queued != id);
        }
        job.update(|info| info.status = DownloadStatus::Paused);
        true
    }

    /// Resume a paused job, or retry a failed one.
    pub fn resume(&self, id: i64) -> bool {
        let Some(job) = self.find(id) else {
            return false;
        };
        match job.status() {
            DownloadStatus::Completed | DownloadStatus::Running => return true,
            DownloadStatus::Paused => {
                job.paused.store(false, Ordering::SeqCst);
                if job.started.load(Ordering::SeqCst) {
                    job.update(|info| info.status = DownloadStatus::Running);
                } else {
                    job.update(|info| info.status = DownloadStatus::Queued);
                    lock(&self.inner.queue).push_back(id);
                    self.inner.queue_cv.notify_one();
                }
            }
            DownloadStatus::Failed => {
                job.removed.store(false, Ordering::SeqCst);
                job.paused.store(false, Ordering::SeqCst);
                job.started.store(false, Ordering::SeqCst);
                job.update(|info| {
                    info.status = DownloadStatus::Queued;
                    info.error.clear();
                });
                lock(&self.inner.queue).push_back(id);
                self.inner.queue_cv.notify_one();
            }
            DownloadStatus::Queued => {
                job.paused.store(false, Ordering::SeqCst);
            }
        }
        true
    }

    /// Remove a job and its partial chapter directory.
    pub fn remove(&self, id: i64) -> bool {
        let job = {
            let mut jobs = lock(&self.inner.jobs);
            let Some(position) = jobs.iter().position(|job| lock(&job.info).id == id) else {
                return false;
            };
            jobs.remove(position)
        };

        job.removed.store(true, Ordering::SeqCst);
        job.paused.store(false, Ordering::SeqCst);
        lock(&self.inner.queue).retain(|queued| *queued != id);
        self.inner.queue_cv.notify_one();

        // Remove immediately so a completed job (whose worker already exited)
        // is cleaned too. A still-running worker repeats this cleanup after it
        // notices the removal, which also covers files written in-flight.
        cleanup_removed(&job);
        true
    }

    fn find(&self, id: i64) -> Option<Arc<JobInner>> {
        lock(&self.inner.jobs)
            .iter()
            .find(|job| lock(&job.info).id == id)
            .cloned()
    }

    fn find_by_chapter(&self, comic_id: i64, chapter_id: i64) -> Option<Arc<JobInner>> {
        lock(&self.inner.jobs)
            .iter()
            .find(|job| {
                let info = lock(&job.info);
                info.comic_id == comic_id && info.chapter_id == chapter_id
            })
            .cloned()
    }
}

/// Default download root (`<data>/downloads`).
pub fn downloads_root() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join("downloads"))
}

fn dispatch(inner: Arc<ManagerInner>) {
    loop {
        let id = {
            let mut queue = lock(&inner.queue);
            while queue.is_empty() {
                queue = inner
                    .queue_cv
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            match queue.pop_front() {
                Some(id) => id,
                None => continue,
            }
        };

        let Some(job) = lock(&inner.jobs)
            .iter()
            .find(|job| lock(&job.info).id == id)
            .cloned()
        else {
            continue;
        };
        if job.is_removed() {
            continue;
        }
        // A pause before the worker starts is handled by removing the queued
        // entry in `pause`; resume puts it back.
        if job.is_paused() && !job.started.load(Ordering::SeqCst) {
            continue;
        }

        acquire_slot(&inner);
        job.started.store(true, Ordering::SeqCst);

        let slot = SlotGuard {
            inner: Arc::clone(&inner),
        };
        let job_for_worker = Arc::clone(&job);
        let page_workers = inner.page_workers;
        let spawn = std::thread::Builder::new()
            .name(format!("m18c-download-{id}"))
            .spawn(move || {
                run_job(&job_for_worker, page_workers);
                drop(slot);
            });
        if let Err(err) = spawn {
            job.update(|info| {
                info.status = DownloadStatus::Failed;
                info.error = truncate_error(&format!("failed to start worker: {err}"));
            });
        }
    }
}

struct SlotGuard {
    inner: Arc<ManagerInner>,
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        let mut active = lock(&self.inner.active);
        *active = active.saturating_sub(1);
        self.inner.slot_cv.notify_one();
    }
}

fn acquire_slot(inner: &ManagerInner) {
    let mut active = lock(&inner.active);
    while *active >= inner.max_active {
        active = inner
            .slot_cv
            .wait(active)
            .unwrap_or_else(PoisonError::into_inner);
    }
    *active += 1;
}

fn wait_if_paused(job: &JobInner) -> bool {
    loop {
        if job.is_removed() {
            return false;
        }
        if !job.is_paused() {
            return true;
        }
        std::thread::sleep(PAUSE_POLL_INTERVAL);
    }
}

fn run_job(job: &JobInner, page_workers: usize) {
    if job.is_removed() {
        cleanup_removed(job);
        return;
    }

    let request = job.snapshot();
    if !wait_if_paused(job) {
        cleanup_removed(job);
        return;
    }
    job.update(|info| info.status = DownloadStatus::Running);

    let chapter = match job.client.get_chapter(request.chapter_id) {
        Ok(chapter) => chapter,
        Err(err) => {
            if !job.is_removed() {
                let message = truncate_error(&err.to_string());
                job.update(|info| {
                    info.status = DownloadStatus::Failed;
                    info.error = message;
                });
            }
            return;
        }
    };
    if job.is_removed() {
        cleanup_removed(job);
        return;
    }

    let images = chapter.images;
    let total = usize_to_u32(images.len());
    let chapter_dir = request.output_dir.clone();
    if let Err(err) = std::fs::create_dir_all(&chapter_dir) {
        job.update(|info| {
            info.status = DownloadStatus::Failed;
            info.error = truncate_error(&format!("cannot create directory: {err}"));
        });
        return;
    }

    let downloaded = count_existing(&chapter_dir, &images);
    let completed = !images.is_empty() && downloaded >= total;
    job.update(|info| {
        info.chapter_title = chapter.title;
        info.total = total;
        info.downloaded = downloaded;
    });

    let initial_record = record_chapter(job, &chapter_dir, &images, downloaded, completed);
    if job.is_removed() {
        cleanup_removed(job);
        return;
    }
    if completed {
        finish(job, initial_record.as_ref().err().map(ToString::to_string));
        return;
    }

    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    let workers = page_workers.max(1).min(images.len().max(1));
    let chapter_id = request.chapter_id;

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    if !wait_if_paused(job) {
                        return;
                    }
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    let Some(filename) = images.get(index) else {
                        return;
                    };
                    let destination = page_file(&chapter_dir, index, filename);
                    if destination.exists() {
                        continue;
                    }

                    match page_cache::get_page_path(&job.client, chapter_id, filename) {
                        Ok(source) => {
                            let result = std::fs::read(&source)
                                .map_err(|err| JmError::Storage(err.to_string()))
                                .and_then(|bytes| storage::write_atomic(&destination, &bytes));
                            match result {
                                Ok(()) => job.update(|info| {
                                    info.downloaded = info.downloaded.saturating_add(1);
                                }),
                                Err(err) => {
                                    lock(&failures).push(format!("page {}: {err}", index + 1));
                                }
                            }
                        }
                        Err(err) => {
                            lock(&failures).push(format!("page {}: {err}", index + 1));
                        }
                    }
                }
            });
        }
    });

    if job.is_removed() {
        cleanup_removed(job);
        return;
    }

    let failed = {
        let mut failures = lock(&failures);
        std::mem::take(&mut *failures)
    };
    let downloaded = job.snapshot().downloaded.min(total);
    let completed = downloaded >= total && failed.is_empty();
    let record = record_chapter(job, &chapter_dir, &images, downloaded, completed);
    if job.is_removed() {
        cleanup_removed(job);
        return;
    }
    let record_error = record.as_ref().err().map(ToString::to_string);
    finish(
        job,
        if failed.is_empty() {
            record_error
        } else {
            Some(failure_message(&failed, downloaded, total))
        },
    );
}

fn finish(job: &JobInner, error: Option<String>) {
    match error {
        Some(error) => job.update(|info| {
            info.status = DownloadStatus::Failed;
            info.error = truncate_error(&error);
        }),
        None => job.update(|info| {
            info.status = DownloadStatus::Completed;
            info.error.clear();
        }),
    }
}

fn failure_message(failed: &[String], downloaded: u32, total: u32) -> String {
    let detail = failed
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "{} page(s) failed ({downloaded}/{total} saved): {detail}",
        failed.len()
    )
}

fn truncate_error(value: &str) -> String {
    let mut chars = value.chars();
    let truncated: String = chars.by_ref().take(MAX_ERROR_CHARS).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn usize_to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn page_extension(filename: &str) -> &'static str {
    if filename.to_ascii_lowercase().ends_with(".gif") {
        "gif"
    } else {
        "jpg"
    }
}

fn page_file(directory: &Path, index: usize, filename: &str) -> PathBuf {
    directory.join(format!("{:04}.{}", index + 1, page_extension(filename)))
}

fn count_existing(directory: &Path, images: &[String]) -> u32 {
    usize_to_u32(
        images
            .iter()
            .enumerate()
            .filter(|(index, filename)| page_file(directory, *index, filename).is_file())
            .count(),
    )
}

fn upsert_chapter(manifest: &mut ComicManifest, entry: ChapterManifestEntry) {
    if let Some(existing) = manifest
        .chapters
        .iter_mut()
        .find(|chapter| chapter.id == entry.id)
    {
        *existing = entry;
    } else {
        manifest.chapters.push(entry);
    }
    manifest.chapters.sort_by_key(|chapter| chapter.id);
    manifest.updated_at = now_unix();
}

fn record_chapter(
    job: &JobInner,
    chapter_dir: &Path,
    images: &[String],
    downloaded: u32,
    completed: bool,
) -> Result<(), JmError> {
    let info = job.snapshot();
    let updated_at = now_unix();
    let chapter_manifest = ChapterManifest {
        version: MANIFEST_VERSION,
        comic_id: info.comic_id,
        chapter_id: info.chapter_id,
        title: info.chapter_title.clone(),
        pages: usize_to_u32(images.len()),
        downloaded,
        completed,
        images: images.to_vec(),
        updated_at,
    };
    let bytes = serde_json::to_vec_pretty(&chapter_manifest)
        .map_err(|err| JmError::Storage(format!("cannot encode chapter manifest: {err}")))?;
    storage::write_atomic(&chapter_dir.join(CHAPTER_MANIFEST), &bytes)?;

    let comic_dir = chapter_dir
        .parent()
        .ok_or_else(|| JmError::Storage("chapter directory has no parent".to_owned()))?;
    let comic_path = comic_dir.join(COMIC_MANIFEST);

    let _guard = lock(&MANIFEST_LOCK);
    let mut comic = read_comic_manifest(&comic_path, &info);
    comic.id = info.comic_id;
    if !info.comic_name.is_empty() {
        comic.name = info.comic_name.clone();
    }
    if !info.cover_url.is_empty() {
        comic.cover_url = info.cover_url.clone();
    }
    upsert_chapter(
        &mut comic,
        ChapterManifestEntry {
            id: info.chapter_id,
            title: info.chapter_title.clone(),
            pages: chapter_manifest.pages,
            downloaded,
            completed,
            updated_at,
        },
    );
    let bytes = serde_json::to_vec_pretty(&comic)
        .map_err(|err| JmError::Storage(format!("cannot encode comic manifest: {err}")))?;
    storage::write_atomic(&comic_path, &bytes)
}

fn read_comic_manifest(path: &Path, info: &DownloadJob) -> ComicManifest {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ComicManifest>(&bytes).ok())
        .unwrap_or_else(|| ComicManifest {
            version: MANIFEST_VERSION,
            id: info.comic_id,
            name: info.comic_name.clone(),
            cover_url: info.cover_url.clone(),
            chapters: Vec::new(),
            updated_at: now_unix(),
        })
}

fn cleanup_removed(job: &JobInner) {
    let info = job.snapshot();
    let _ = std::fs::remove_dir_all(&info.output_dir);
    let Some(comic_dir) = info.output_dir.parent() else {
        return;
    };

    let path = comic_dir.join(COMIC_MANIFEST);
    let _guard = lock(&MANIFEST_LOCK);
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let Ok(mut manifest) = serde_json::from_slice::<ComicManifest>(&bytes) else {
        return;
    };
    manifest
        .chapters
        .retain(|chapter| chapter.id != info.chapter_id);
    if manifest.chapters.is_empty() {
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(comic_dir);
    } else {
        manifest.updated_at = now_unix();
        if let Ok(bytes) = serde_json::to_vec_pretty(&manifest) {
            let _ = storage::write_atomic(&path, &bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("m18c-download-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn page_file_uses_index_and_extension() {
        let directory = Path::new("/tmp/example");
        assert_eq!(
            page_file(directory, 0, "00001.webp"),
            PathBuf::from("/tmp/example/0001.jpg")
        );
        assert_eq!(
            page_file(directory, 9, "00010.gif"),
            PathBuf::from("/tmp/example/0010.gif")
        );
    }

    #[test]
    fn count_existing_ignores_missing_pages() {
        let directory = temp_dir("count");
        let images = [
            "00001.webp".to_owned(),
            "00002.webp".to_owned(),
            "00003.webp".to_owned(),
        ];
        std::fs::write(page_file(&directory, 0, &images[0]), b"a").unwrap();
        std::fs::write(page_file(&directory, 2, &images[2]), b"c").unwrap();

        assert_eq!(count_existing(&directory, &images), 2);
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn manifest_upsert_replaces_existing_entry() {
        let mut manifest = ComicManifest {
            version: MANIFEST_VERSION,
            id: 1,
            name: "comic".to_owned(),
            cover_url: String::new(),
            chapters: Vec::new(),
            updated_at: 0,
        };
        let first = ChapterManifestEntry {
            id: 10,
            title: "one".to_owned(),
            pages: 3,
            downloaded: 0,
            completed: false,
            updated_at: 0,
        };
        upsert_chapter(&mut manifest, first.clone());
        upsert_chapter(
            &mut manifest,
            ChapterManifestEntry {
                downloaded: 3,
                completed: true,
                ..first
            },
        );

        assert_eq!(manifest.chapters.len(), 1);
        assert!(manifest.chapters[0].completed);
        assert_eq!(manifest.chapters[0].downloaded, 3);
    }

    #[test]
    fn record_chapter_writes_both_manifests() {
        let root = temp_dir("manifest");
        let chapter_dir = root.join("7").join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        let images = vec!["00001.webp".to_owned(), "00002.webp".to_owned()];
        let info = DownloadJob {
            id: 1,
            comic_id: 7,
            comic_name: "Comic".to_owned(),
            cover_url: "cover".to_owned(),
            chapter_id: 8,
            chapter_title: "Chapter".to_owned(),
            downloaded: 1,
            total: 2,
            status: DownloadStatus::Running,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            started: AtomicBool::new(true),
        };

        record_chapter(&job, &chapter_dir, &images, 1, false).unwrap();

        let chapter_bytes = std::fs::read(chapter_dir.join(CHAPTER_MANIFEST)).unwrap();
        let chapter: ChapterManifest = serde_json::from_slice(&chapter_bytes).unwrap();
        assert_eq!(chapter.pages, 2);
        assert_eq!(chapter.downloaded, 1);
        assert_eq!(chapter.images, images);

        let comic_bytes = std::fs::read(root.join("7").join(COMIC_MANIFEST)).unwrap();
        let comic: ComicManifest = serde_json::from_slice(&comic_bytes).unwrap();
        assert_eq!(comic.name, "Comic");
        assert_eq!(comic.chapters.len(), 1);
        assert_eq!(comic.chapters[0].id, 8);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn remove_completed_job_cleans_files_immediately() {
        let root = temp_dir("remove-completed");
        let chapter_dir = root.join("7").join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        let images = vec!["00001.webp".to_owned()];
        std::fs::write(page_file(&chapter_dir, 0, &images[0]), b"page").unwrap();
        let info = DownloadJob {
            id: 1,
            comic_id: 7,
            comic_name: "Comic".to_owned(),
            cover_url: "cover".to_owned(),
            chapter_id: 8,
            chapter_title: "Chapter".to_owned(),
            downloaded: 1,
            total: 1,
            status: DownloadStatus::Completed,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = Arc::new(JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            started: AtomicBool::new(true),
        });
        record_chapter(&job, &chapter_dir, &images, 1, true).unwrap();

        let manager = DownloadManager::new();
        lock(&manager.inner.jobs).push(Arc::clone(&job));

        assert!(manager.remove(1));
        assert!(manager.get(1).is_none());
        assert!(!chapter_dir.exists());
        assert!(!root.join("7").join(COMIC_MANIFEST).exists());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn cleanup_removed_deletes_files_and_manifest_entry() {
        let root = temp_dir("cleanup");
        let chapter_dir = root.join("7").join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        let images = vec!["00001.webp".to_owned()];
        std::fs::write(page_file(&chapter_dir, 0, &images[0]), b"page").unwrap();
        let info = DownloadJob {
            id: 1,
            comic_id: 7,
            comic_name: "Comic".to_owned(),
            cover_url: "cover".to_owned(),
            chapter_id: 8,
            chapter_title: "Chapter".to_owned(),
            downloaded: 1,
            total: 1,
            status: DownloadStatus::Completed,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(true),
            started: AtomicBool::new(true),
        };
        record_chapter(&job, &chapter_dir, &images, 1, true).unwrap();

        cleanup_removed(&job);

        assert!(!chapter_dir.exists());
        assert!(!root.join("7").join(COMIC_MANIFEST).exists());

        let _ = std::fs::remove_dir_all(root);
    }
}
