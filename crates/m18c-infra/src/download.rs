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

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::jm::JmClient;
use crate::{JmError, library, page_cache, settings, storage};

const DEFAULT_ACTIVE_CHAPTERS: usize = 2;
const DEFAULT_PAGE_WORKERS: usize = 4;
const COMIC_MANIFEST: &str = "comic.json";
const CHAPTER_MANIFEST: &str = "chapter.json";
const QUEUE_FILE: &str = "downloads.json";
const MANIFEST_VERSION: u32 = 1;
const QUEUE_VERSION: u32 = 1;
const MAX_HISTORY: usize = 200;
const MAX_ERROR_CHARS: usize = 600;
const PAUSE_POLL_INTERVAL: Duration = Duration::from_millis(120);
const PERSIST_INTERVAL_MS: u64 = 750;

static MANIFEST_LOCK: Mutex<()> = Mutex::new(());
static COVER_LOCK: Mutex<()> = Mutex::new(());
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

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}

/// Lifecycle of one chapter download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadJob {
    pub id: i64,
    pub comic_id: i64,
    pub comic_name: String,
    pub cover_url: String,
    pub chapter_id: i64,
    pub chapter_title: String,
    pub downloaded: u32,
    pub total: u32,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub speed_bps: u64,
    #[serde(default)]
    pub eta_secs: u32,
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
    pub exports: ExportState,
    #[serde(default)]
    pub updated_at: u64,
}

/// Export files recorded in a chapter manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportState {
    pub cbz: Option<String>,
    pub pdf: Option<String>,
    pub updated_at: u64,
}

fn manifest_version() -> u32 {
    MANIFEST_VERSION
}

/// Persisted queue snapshot (`<data_dir>/downloads.json`).
#[derive(Debug, Serialize, Deserialize)]
struct PersistedQueue {
    #[serde(default = "manifest_version")]
    version: u32,
    #[serde(default = "default_next_id")]
    next_id: i64,
    #[serde(default)]
    jobs: Vec<DownloadJob>,
}

fn default_next_id() -> i64 {
    1
}

struct JobInner {
    info: Mutex<DownloadJob>,
    client: Arc<JmClient>,
    speed: Mutex<SpeedMeter>,
    paused: AtomicBool,
    removed: AtomicBool,
    delete_files: AtomicBool,
    started: AtomicBool,
}

struct SpeedMeter {
    last_sample: Instant,
    bytes: u64,
    pages: u32,
    sample_bytes: u64,
    sample_pages: u32,
    ema_bps: f64,
    ema_pps: f64,
}

impl SpeedMeter {
    fn new(bytes: u64, pages: u32) -> Self {
        Self {
            last_sample: Instant::now(),
            bytes,
            pages,
            sample_bytes: bytes,
            sample_pages: pages,
            ema_bps: 0.0,
            ema_pps: 0.0,
        }
    }

    fn record(&mut self, bytes: u64) -> (u64, f64) {
        self.bytes = self.bytes.saturating_add(bytes);
        self.pages = self.pages.saturating_add(1);
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample).as_secs_f64();
        if elapsed >= 0.5 {
            let delta_bytes = self.bytes.saturating_sub(self.sample_bytes);
            let delta_pages = self.pages.saturating_sub(self.sample_pages);
            let bps = delta_bytes as f64 / elapsed;
            let pps = f64::from(delta_pages) / elapsed;
            self.ema_bps = if self.ema_bps == 0.0 {
                bps
            } else {
                self.ema_bps * 0.7 + bps * 0.3
            };
            self.ema_pps = if self.ema_pps == 0.0 {
                pps
            } else {
                self.ema_pps * 0.7 + pps * 0.3
            };
            self.last_sample = now;
            self.sample_bytes = self.bytes;
            self.sample_pages = self.pages;
        }
        (self.ema_bps as u64, self.ema_pps)
    }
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

    fn record_page(&self, bytes: u64) {
        let (speed, pages_per_sec) = {
            let mut meter = lock(&self.speed);
            meter.record(bytes)
        };
        let mut info = lock(&self.info);
        info.downloaded = info.downloaded.saturating_add(1);
        info.bytes = info.bytes.saturating_add(bytes);
        info.speed_bps = speed;
        info.eta_secs = if pages_per_sec > 0.0 && info.total > info.downloaded {
            let remaining = info.total - info.downloaded;
            (f64::from(remaining) / pages_per_sec).ceil() as u32
        } else {
            0
        };
        info.updated_at = now_unix();
    }
}

struct ManagerInner {
    jobs: Mutex<Vec<Arc<JobInner>>>,
    queue: Mutex<VecDeque<i64>>,
    queue_cv: Condvar,
    active: Mutex<usize>,
    slot_cv: Condvar,
    next_id: AtomicI64,
    max_active: AtomicUsize,
    page_workers: AtomicUsize,
    retry_attempts: AtomicUsize,
    retry_base_ms: AtomicU64,
    page_interval_ms: AtomicU64,
    pacer: Mutex<Option<Instant>>,
    last_persist_ms: AtomicU64,
    persist_lock: Mutex<()>,
    restored: AtomicBool,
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
            max_active: AtomicUsize::new(DEFAULT_ACTIVE_CHAPTERS),
            page_workers: AtomicUsize::new(DEFAULT_PAGE_WORKERS),
            retry_attempts: AtomicUsize::new(2),
            retry_base_ms: AtomicU64::new(300),
            page_interval_ms: AtomicU64::new(0),
            pacer: Mutex::new(None),
            last_persist_ms: AtomicU64::new(0),
            persist_lock: Mutex::new(()),
            restored: AtomicBool::new(false),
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

    /// Apply concurrency and retry settings at runtime.
    pub fn configure(
        &self,
        active_chapters: u32,
        page_workers: u32,
        retry_attempts: u32,
        retry_base_ms: u32,
        page_interval_ms: u32,
    ) {
        self.inner.max_active.store(
            usize::try_from(active_chapters)
                .unwrap_or(DEFAULT_ACTIVE_CHAPTERS)
                .clamp(1, 4),
            Ordering::SeqCst,
        );
        self.inner.page_workers.store(
            usize::try_from(page_workers)
                .unwrap_or(DEFAULT_PAGE_WORKERS)
                .clamp(1, 8),
            Ordering::SeqCst,
        );
        self.inner.retry_attempts.store(
            usize::try_from(retry_attempts).unwrap_or(2).min(5),
            Ordering::SeqCst,
        );
        self.inner
            .retry_base_ms
            .store(u64::from(retry_base_ms.clamp(100, 5_000)), Ordering::SeqCst);
        self.inner
            .page_interval_ms
            .store(u64::from(page_interval_ms.min(2_000)), Ordering::SeqCst);
        self.inner.slot_cv.notify_all();
    }

    /// Restore the persisted queue from `<data_dir>/downloads.json`.
    pub fn restore(&self, client: Arc<JmClient>) -> Result<(), JmError> {
        if self.inner.restored.swap(true, Ordering::SeqCst) {
            return Ok(());
        }

        let auto_resume = settings::Settings::load()
            .map(|settings| settings.download.auto_resume)
            .unwrap_or(true);
        let result = self.restore_from(&queue_path()?, client, auto_resume);
        if result.is_err() {
            self.inner.restored.store(false, Ordering::SeqCst);
        }
        result
    }

    /// Restore from an explicit queue file. Used by tests.
    pub fn restore_from(
        &self,
        path: &Path,
        client: Arc<JmClient>,
        auto_resume: bool,
    ) -> Result<(), JmError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(JmError::Storage(err.to_string())),
        };

        let persisted: PersistedQueue = match serde_json::from_str(&text) {
            Ok(queue) => queue,
            Err(err) => {
                tracing::warn!(path = %path.display(), %err, "download queue is invalid");
                let _ = std::fs::rename(path, path.with_extension("broken"));
                return Ok(());
            }
        };

        let mut seen = HashSet::new();
        let mut next_id = persisted.next_id.max(1);
        let mut restored = Vec::new();
        let mut queued = Vec::new();

        for mut info in persisted.jobs {
            if info.id <= 0 || !seen.insert(info.id) {
                continue;
            }
            next_id = next_id.max(info.id.saturating_add(1));

            info.status = match info.status {
                DownloadStatus::Running | DownloadStatus::Queued if auto_resume => {
                    DownloadStatus::Queued
                }
                DownloadStatus::Running | DownloadStatus::Queued => DownloadStatus::Paused,
                other => other,
            };
            if info.output_dir.as_os_str().is_empty()
                && let Ok(root) =
                    settings::Settings::load().and_then(|settings| settings.download_root())
            {
                info.output_dir = root
                    .join(info.comic_id.to_string())
                    .join(info.chapter_id.to_string());
            }
            info.speed_bps = 0;
            info.eta_secs = 0;

            let should_queue = info.status == DownloadStatus::Queued;
            let paused = info.status == DownloadStatus::Paused;
            let id = info.id;
            let speed = SpeedMeter::new(info.bytes, info.downloaded);
            restored.push(Arc::new(JobInner {
                info: Mutex::new(info),
                client: Arc::clone(&client),
                speed: Mutex::new(speed),
                paused: AtomicBool::new(paused),
                removed: AtomicBool::new(false),
                delete_files: AtomicBool::new(true),
                started: AtomicBool::new(false),
            }));
            if should_queue {
                queued.push(id);
            }
        }

        {
            let mut jobs = lock(&self.inner.jobs);
            jobs.extend(restored);
            jobs.sort_by_key(|job| job.snapshot().id);
        }
        self.inner.next_id.store(next_id, Ordering::SeqCst);
        if !queued.is_empty() {
            let mut queue = lock(&self.inner.queue);
            queue.extend(queued);
            self.inner.queue_cv.notify_all();
        }

        persist_state(&self.inner);
        Ok(())
    }

    /// Write the current queue snapshot to `<data_dir>/downloads.json`.
    fn persist_state(&self) {
        persist_state(&self.inner);
    }

    /// Write to an explicit path. Used by tests.
    pub fn persist_to(&self, path: &Path) -> Result<(), JmError> {
        persist_to(&self.inner, path)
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
            let snapshot = existing.snapshot();
            if snapshot.status != DownloadStatus::Completed || snapshot.output_dir.exists() {
                return Ok(snapshot.id);
            }
            // The completed directory disappeared (for example it was deleted
            // outside the app); drop the stale entry and enqueue again.
            self.remove_with_files(snapshot.id, true);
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
            bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            status: DownloadStatus::Queued,
            error: String::new(),
            output_dir: chapter_dir,
            created_at: now,
            updated_at: now,
        };
        let job = Arc::new(JobInner {
            info: Mutex::new(info),
            client,
            speed: Mutex::new(SpeedMeter::new(0, 0)),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            delete_files: AtomicBool::new(true),
            started: AtomicBool::new(false),
        });

        lock(&self.inner.jobs).push(Arc::clone(&job));
        lock(&self.inner.queue).push_back(id);
        self.inner.queue_cv.notify_one();
        self.persist_state();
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
        let changed = self.pause_inner(id);
        if changed {
            self.persist_state();
        }
        changed
    }

    /// Pause several jobs, writing the queue snapshot once.
    pub fn pause_many(&self, ids: &[i64]) -> u32 {
        let changed = ids
            .iter()
            .filter(|id| self.pause_inner(**id))
            .count()
            .try_into()
            .unwrap_or(u32::MAX);
        if changed > 0 {
            self.persist_state();
        }
        changed
    }

    fn pause_inner(&self, id: i64) -> bool {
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
        job.update(|info| {
            info.status = DownloadStatus::Paused;
            info.speed_bps = 0;
            info.eta_secs = 0;
        });
        true
    }

    /// Resume a paused job, or retry a failed one.
    pub fn resume(&self, id: i64) -> bool {
        let changed = self.resume_inner(id);
        if changed {
            self.persist_state();
        }
        changed
    }

    /// Resume several jobs, writing the queue snapshot once.
    pub fn resume_many(&self, ids: &[i64]) -> u32 {
        let changed = ids
            .iter()
            .filter(|id| self.resume_inner(**id))
            .count()
            .try_into()
            .unwrap_or(u32::MAX);
        if changed > 0 {
            self.persist_state();
        }
        changed
    }

    fn resume_inner(&self, id: i64) -> bool {
        let Some(job) = self.find(id) else {
            return false;
        };
        match job.status() {
            DownloadStatus::Completed | DownloadStatus::Running => return false,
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
        self.remove_with_files(id, true)
    }

    /// Remove a job, optionally deleting its chapter directory.
    pub fn remove_with_files(&self, id: i64, delete_files: bool) -> bool {
        let changed = self.remove_inner(id, delete_files);
        if changed {
            self.persist_state();
        }
        changed
    }

    /// Remove several jobs, writing the queue snapshot once.
    pub fn remove_many(&self, ids: &[i64]) -> u32 {
        self.remove_many_with_files(ids, true)
    }

    /// Remove several jobs, optionally deleting their chapter directories.
    pub fn remove_many_with_files(&self, ids: &[i64], delete_files: bool) -> u32 {
        let changed = ids
            .iter()
            .filter(|id| self.remove_inner(**id, delete_files))
            .count()
            .try_into()
            .unwrap_or(u32::MAX);
        if changed > 0 {
            self.persist_state();
        }
        changed
    }

    fn remove_inner(&self, id: i64, delete_files: bool) -> bool {
        let job = {
            let mut jobs = lock(&self.inner.jobs);
            let Some(position) = jobs.iter().position(|job| lock(&job.info).id == id) else {
                return false;
            };
            jobs.remove(position)
        };

        job.delete_files.store(delete_files, Ordering::SeqCst);
        job.removed.store(true, Ordering::SeqCst);
        job.paused.store(false, Ordering::SeqCst);
        lock(&self.inner.queue).retain(|queued| *queued != id);
        self.inner.queue_cv.notify_one();

        // A still-running worker repeats this cleanup after it notices the
        // removal, which also covers files written in-flight.
        if delete_files {
            cleanup_removed(&job);
        }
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

/// Default download root (settings override, else `<data>/downloads`).
pub fn downloads_root() -> Result<PathBuf, JmError> {
    settings::Settings::load()?.download_root()
}

fn queue_path() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join(QUEUE_FILE))
}

fn persist_state(inner: &ManagerInner) {
    let _guard = lock(&inner.persist_lock);
    inner.last_persist_ms.store(now_millis(), Ordering::SeqCst);
    let Ok(path) = queue_path() else {
        return;
    };
    if let Err(err) = persist_to(inner, &path) {
        tracing::warn!(%err, "download queue persistence failed");
    }
}

fn maybe_persist(inner: &ManagerInner) {
    let now = now_millis();
    let last = inner.last_persist_ms.load(Ordering::SeqCst);
    if now.saturating_sub(last) < PERSIST_INTERVAL_MS {
        return;
    }
    persist_state(inner);
}

fn persist_to(inner: &ManagerInner, path: &Path) -> Result<(), JmError> {
    let (next_id, jobs) = {
        let mut jobs = lock(&inner.jobs);
        prune_history(&mut jobs);
        (
            inner.next_id.load(Ordering::SeqCst),
            jobs.iter().map(|job| job.snapshot()).collect::<Vec<_>>(),
        )
    };
    let mut jobs = jobs;
    jobs.sort_by_key(|job| job.id);
    let queue = PersistedQueue {
        version: QUEUE_VERSION,
        next_id,
        jobs,
    };
    let bytes = serde_json::to_vec_pretty(&queue)
        .map_err(|err| JmError::Storage(format!("cannot encode download queue: {err}")))?;
    storage::write_atomic(path, &bytes)
}

fn prune_history(jobs: &mut Vec<Arc<JobInner>>) {
    let terminal = jobs
        .iter()
        .filter(|job| job.snapshot().status.is_terminal())
        .count();
    if terminal <= MAX_HISTORY {
        return;
    }
    let mut remove = terminal - MAX_HISTORY;
    jobs.retain(|job| {
        if remove > 0 && job.snapshot().status.is_terminal() {
            remove -= 1;
            false
        } else {
            true
        }
    });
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
        let page_workers = inner.page_workers.load(Ordering::SeqCst);
        let inner_for_worker = Arc::clone(&inner);
        let spawn = std::thread::Builder::new()
            .name(format!("m18c-download-{id}"))
            .spawn(move || {
                run_job(&inner_for_worker, &job_for_worker, page_workers);
                drop(slot);
            });
        if let Err(err) = spawn {
            job.update(|info| {
                info.status = DownloadStatus::Failed;
                info.error = truncate_error(&format!("failed to start worker: {err}"));
            });
            persist_state(&inner);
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
    let max_active = inner.max_active.load(Ordering::SeqCst);
    let mut active = lock(&inner.active);
    while *active >= max_active {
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

fn pace(inner: &ManagerInner) {
    let interval = inner.page_interval_ms.load(Ordering::SeqCst);
    if interval == 0 {
        return;
    }
    let mut pacer = lock(&inner.pacer);
    let now = Instant::now();
    if let Some(last) = *pacer {
        let next = last + Duration::from_millis(interval);
        if next > now {
            std::thread::sleep(next - now);
        }
    }
    *pacer = Some(Instant::now());
}

fn run_job(inner: &Arc<ManagerInner>, job: &JobInner, page_workers: usize) {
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
    persist_state(inner);

    if let Some(comic_dir) = request.output_dir.parent() {
        cache_cover(job, comic_dir, &request.cover_url);
    }

    let chapter = match job.client.get_chapter(request.chapter_id) {
        Ok(chapter) => chapter,
        Err(err) => {
            if !job.is_removed() {
                let message = truncate_error(&err.to_string());
                job.update(|info| {
                    info.status = DownloadStatus::Failed;
                    info.error = message;
                });
                persist_state(inner);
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
        persist_state(inner);
        return;
    }

    let downloaded = count_existing(&chapter_dir, &images);
    let existing_bytes = existing_bytes(&chapter_dir, &images);
    let completed = !images.is_empty() && downloaded >= total;
    job.update(|info| {
        info.chapter_title = chapter.title;
        info.total = total;
        info.downloaded = downloaded;
        info.bytes = existing_bytes;
    });
    *lock(&job.speed) = SpeedMeter::new(existing_bytes, downloaded);

    let initial_record = record_chapter(job, &chapter_dir, &images, downloaded, completed);
    if job.is_removed() {
        cleanup_removed(job);
        return;
    }
    persist_state(inner);
    if completed {
        finish(job, initial_record.as_ref().err().map(ToString::to_string));
        persist_state(inner);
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

                    let max_attempts =
                        usize_to_u32(inner.retry_attempts.load(Ordering::SeqCst)).saturating_add(1);
                    let base_ms = inner.retry_base_ms.load(Ordering::SeqCst);
                    let mut attempt = 0u32;
                    loop {
                        if !wait_if_paused(job) {
                            return;
                        }
                        pace(inner);
                        match page_cache::get_page_path(&job.client, chapter_id, filename) {
                            Ok(source) => {
                                let bytes = match std::fs::read(&source) {
                                    Ok(bytes) => bytes,
                                    Err(err) => {
                                        lock(&failures).push(format!(
                                            "page {}: {}",
                                            index + 1,
                                            JmError::Storage(err.to_string())
                                        ));
                                        break;
                                    }
                                };
                                let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
                                if let Err(err) = storage::write_atomic(&destination, &bytes) {
                                    lock(&failures).push(format!("page {}: {err}", index + 1));
                                } else {
                                    job.record_page(size);
                                    maybe_persist(inner);
                                }
                                break;
                            }
                            Err(err) => {
                                attempt += 1;
                                if attempt < max_attempts {
                                    let delay = base_ms
                                        .saturating_mul(1u64 << (attempt - 1).min(4))
                                        .min(10_000);
                                    std::thread::sleep(Duration::from_millis(delay));
                                    continue;
                                }
                                lock(&failures).push(format!("page {}: {err}", index + 1));
                                break;
                            }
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
    persist_state(inner);
}

fn cache_cover(job: &JobInner, comic_dir: &Path, cover_url: &str) {
    if cover_url.is_empty() {
        return;
    }
    let path = comic_dir.join(library::LIBRARY_COVER);
    if path.is_file() {
        return;
    }
    let Some(bytes) = job
        .client
        .fetch_cover(cover_url)
        .map_err(|err| tracing::warn!(%err, "failed to fetch cover"))
        .ok()
    else {
        return;
    };
    if bytes.is_empty() {
        return;
    }
    let _guard = lock(&COVER_LOCK);
    if path.is_file() {
        return;
    }
    if let Err(err) = storage::write_atomic(&path, &bytes) {
        tracing::warn!(%err, "failed to cache cover");
    }
}

fn finish(job: &JobInner, error: Option<String>) {
    match error {
        Some(error) => job.update(|info| {
            info.status = DownloadStatus::Failed;
            info.error = truncate_error(&error);
            info.speed_bps = 0;
            info.eta_secs = 0;
        }),
        None => job.update(|info| {
            info.status = DownloadStatus::Completed;
            info.error.clear();
            info.speed_bps = 0;
            info.eta_secs = 0;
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

fn existing_bytes(directory: &Path, images: &[String]) -> u64 {
    images
        .iter()
        .enumerate()
        .filter_map(|(index, filename)| {
            page_file(directory, index, filename)
                .metadata()
                .ok()
                .filter(|metadata| metadata.is_file())
                .map(|metadata| metadata.len())
        })
        .fold(0u64, u64::saturating_add)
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

fn read_existing_exports(chapter_dir: &Path) -> ExportState {
    std::fs::read(chapter_dir.join(CHAPTER_MANIFEST))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ChapterManifest>(&bytes).ok())
        .map(|manifest| manifest.exports)
        .unwrap_or_default()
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
    let exports = read_existing_exports(chapter_dir);
    let chapter_manifest = ChapterManifest {
        version: MANIFEST_VERSION,
        comic_id: info.comic_id,
        chapter_id: info.chapter_id,
        title: info.chapter_title.clone(),
        pages: usize_to_u32(images.len()),
        downloaded,
        completed,
        images: images.to_vec(),
        exports,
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
    if !job.delete_files.load(Ordering::SeqCst) {
        return;
    }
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
            bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            status: DownloadStatus::Running,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            speed: Mutex::new(SpeedMeter::new(0, 0)),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            delete_files: AtomicBool::new(true),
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
            bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            status: DownloadStatus::Completed,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = Arc::new(JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            speed: Mutex::new(SpeedMeter::new(0, 0)),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            delete_files: AtomicBool::new(true),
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
    fn queue_round_trip_restores_running_as_paused() {
        let root = temp_dir("queue-roundtrip");
        let path = root.join("downloads.json");
        let client = Arc::new(JmClient::new().unwrap());
        let info = DownloadJob {
            id: 5,
            comic_id: 7,
            comic_name: "Comic".to_owned(),
            cover_url: "cover".to_owned(),
            chapter_id: 8,
            chapter_title: "Chapter".to_owned(),
            downloaded: 4,
            total: 10,
            bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            status: DownloadStatus::Running,
            error: String::new(),
            output_dir: root.join("7").join("8"),
            created_at: 1,
            updated_at: 2,
        };
        let manager = DownloadManager::new();
        {
            let job = Arc::new(JobInner {
                info: Mutex::new(info),
                client: Arc::clone(&client),
                speed: Mutex::new(SpeedMeter::new(0, 0)),
                paused: AtomicBool::new(false),
                removed: AtomicBool::new(false),
                delete_files: AtomicBool::new(true),
                started: AtomicBool::new(false),
            });
            lock(&manager.inner.jobs).push(job);
            manager.inner.next_id.store(6, Ordering::SeqCst);
        }
        manager.persist_to(&path).unwrap();

        let restored = DownloadManager::new();
        restored.restore_from(&path, client, false).unwrap();
        let jobs = restored.list();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].id, 5);
        assert_eq!(jobs[0].status, DownloadStatus::Paused);
        assert_eq!(jobs[0].downloaded, 4);
        assert_eq!(jobs[0].total, 10);
        assert!(lock(&restored.inner.queue).is_empty());
        assert_eq!(restored.inner.next_id.load(Ordering::SeqCst), 6);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn remove_record_keeps_chapter_files() {
        let root = temp_dir("remove-record");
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
            bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            status: DownloadStatus::Completed,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = Arc::new(JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            speed: Mutex::new(SpeedMeter::new(0, 0)),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(false),
            delete_files: AtomicBool::new(true),
            started: AtomicBool::new(true),
        });
        record_chapter(&job, &chapter_dir, &images, 1, true).unwrap();

        let manager = DownloadManager::new();
        lock(&manager.inner.jobs).push(Arc::clone(&job));
        assert!(manager.remove_with_files(1, false));
        assert!(manager.list().is_empty());
        assert!(chapter_dir.is_dir());
        assert!(page_file(&chapter_dir, 0, &images[0]).is_file());
        assert!(root.join("7").join(COMIC_MANIFEST).is_file());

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
            bytes: 0,
            speed_bps: 0,
            eta_secs: 0,
            status: DownloadStatus::Completed,
            error: String::new(),
            output_dir: chapter_dir.clone(),
            created_at: 0,
            updated_at: 0,
        };
        let job = JobInner {
            info: Mutex::new(info),
            client: Arc::new(JmClient::new().unwrap()),
            speed: Mutex::new(SpeedMeter::new(0, 0)),
            paused: AtomicBool::new(false),
            removed: AtomicBool::new(true),
            delete_files: AtomicBool::new(true),
            started: AtomicBool::new(true),
        };
        record_chapter(&job, &chapter_dir, &images, 1, true).unwrap();

        cleanup_removed(&job);

        assert!(!chapter_dir.exists());
        assert!(!root.join("7").join(COMIC_MANIFEST).exists());

        let _ = std::fs::remove_dir_all(root);
    }
}
