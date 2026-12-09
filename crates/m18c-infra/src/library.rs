//! Local library scanning and offline reading helpers.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::download::{ChapterManifest, ChapterManifestEntry, ComicManifest, DownloadManager};
use crate::{JmError, settings, storage};

/// Cover file kept next to a comic manifest for offline display.
pub const LIBRARY_COVER: &str = "cover.jpg";

const LIBRARY_INDEX: &str = "library.json";
const LIBRARY_INDEX_VERSION: u32 = 1;

static INDEX_WRITE_LOCK: Mutex<()> = Mutex::new(());

/// One downloaded comic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryComic {
    pub comic_id: i64,
    pub name: String,
    pub cover_url: String,
    pub chapters: Vec<LibraryChapter>,
    pub pages: u32,
    pub downloaded_pages: u32,
    pub bytes: u64,
    pub updated_at: u64,
    pub path: PathBuf,
    #[serde(default)]
    pub local_cover_path: Option<PathBuf>,
}

/// One chapter inside a downloaded comic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryChapter {
    pub chapter_id: i64,
    pub title: String,
    pub pages: u32,
    pub downloaded: u32,
    pub completed: bool,
    pub updated_at: u64,
    pub path: PathBuf,
}

/// A locally available chapter ready for the reader.
#[derive(Debug, Clone)]
pub struct LocalChapter {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub title: String,
    pub images: Vec<String>,
    pub completed: bool,
}

/// Result of deleting local library content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeleteReport {
    pub chapters: u32,
    pub comics: u32,
    pub bytes: u64,
}

/// Delete selected chapters from one downloaded comic.
pub fn delete_chapters(
    comic_id: i64,
    chapter_ids: &[i64],
    delete_exports: bool,
) -> Result<DeleteReport, JmError> {
    let root = settings::Settings::load()?.download_root()?;
    delete_chapters_from(&root, comic_id, chapter_ids, delete_exports)
}

/// Delete selected chapters from an explicit download root.
pub fn delete_chapters_from(
    root: &Path,
    comic_id: i64,
    chapter_ids: &[i64],
    delete_exports: bool,
) -> Result<DeleteReport, JmError> {
    let mut report = DeleteReport::default();
    if comic_id <= 0 {
        return Ok(report);
    }
    let targets: HashSet<i64> = chapter_ids.iter().copied().filter(|id| *id > 0).collect();
    if targets.is_empty() {
        return Ok(report);
    }

    let comic_dir = root.join(comic_id.to_string());
    let Some(mut comic) = read_json::<ComicManifest>(&comic_dir.join("comic.json")) else {
        return Ok(report);
    };

    // Read sizes and recorded exports before a download job can remove the dir.
    for chapter in comic
        .chapters
        .iter()
        .filter(|chapter| targets.contains(&chapter.id))
    {
        let chapter_dir = comic_dir.join(chapter.id.to_string());
        report.bytes = report.bytes.saturating_add(directory_size(&chapter_dir));
        if delete_exports {
            delete_chapter_exports(&chapter_dir, root);
        }
    }

    // Stop queued/running workers before touching their output directories.
    let manager = DownloadManager::global();
    let job_ids: Vec<i64> = manager
        .list()
        .into_iter()
        .filter(|job| job.comic_id == comic_id && targets.contains(&job.chapter_id))
        .map(|job| job.id)
        .collect();
    manager.remove_many_with_files(&job_ids, false);

    for chapter in comic
        .chapters
        .iter()
        .filter(|chapter| targets.contains(&chapter.id))
    {
        let chapter_dir = comic_dir.join(chapter.id.to_string());
        if chapter_dir.is_dir() {
            remove_dir_if_exists(&chapter_dir)?;
            report.chapters = report.chapters.saturating_add(1);
        }
    }

    let before = comic.chapters.len();
    comic
        .chapters
        .retain(|chapter| !targets.contains(&chapter.id));
    if comic.chapters.len() == before {
        return Ok(report);
    }
    comic.updated_at = now_unix();

    if comic.chapters.is_empty() {
        report.bytes = report.bytes.saturating_add(directory_size(&comic_dir));
        if comic_dir.is_dir() {
            remove_dir_if_exists(&comic_dir)?;
            report.comics = 1;
        }
    } else {
        write_json(&comic_dir.join("comic.json"), &comic)?;
    }

    Ok(report)
}

/// Delete entire downloaded comics.
pub fn delete_comics(comic_ids: &[i64], delete_exports: bool) -> Result<DeleteReport, JmError> {
    let root = settings::Settings::load()?.download_root()?;
    delete_comics_from(&root, comic_ids, delete_exports)
}

/// Delete entire comics from an explicit download root.
pub fn delete_comics_from(
    root: &Path,
    comic_ids: &[i64],
    delete_exports: bool,
) -> Result<DeleteReport, JmError> {
    let mut report = DeleteReport::default();
    let mut seen = HashSet::new();
    let manager = DownloadManager::global();

    for comic_id in comic_ids.iter().copied().filter(|id| *id > 0) {
        if !seen.insert(comic_id) {
            continue;
        }
        let comic_dir = root.join(comic_id.to_string());
        if !comic_dir.is_dir() {
            continue;
        }

        let manifest = read_json::<ComicManifest>(&comic_dir.join("comic.json"));
        if delete_exports && let Some(comic) = manifest.as_ref() {
            for chapter in &comic.chapters {
                delete_chapter_exports(&comic_dir.join(chapter.id.to_string()), root);
            }
        }

        report.bytes = report.bytes.saturating_add(directory_size(&comic_dir));

        let job_ids: Vec<i64> = manager
            .list()
            .into_iter()
            .filter(|job| job.comic_id == comic_id)
            .map(|job| job.id)
            .collect();
        manager.remove_many_with_files(&job_ids, false);
        if let Some(comic) = manifest {
            report.chapters = report
                .chapters
                .saturating_add(u32::try_from(comic.chapters.len()).unwrap_or(u32::MAX));
        }
        remove_dir_if_exists(&comic_dir)?;
        report.comics = report.comics.saturating_add(1);
    }

    Ok(report)
}

fn delete_chapter_exports(chapter_dir: &Path, root: &Path) {
    let Some(chapter) = read_json::<ChapterManifest>(&chapter_dir.join("chapter.json")) else {
        return;
    };
    for path in [chapter.exports.cbz, chapter.exports.pdf]
        .into_iter()
        .flatten()
    {
        let path = PathBuf::from(path);
        if !path.is_file() {
            continue;
        }
        // Only remove files inside the download root. Custom export locations
        // are left alone.
        let Ok(canonical) = path.canonicalize() else {
            continue;
        };
        let Ok(root) = root.canonicalize() else {
            continue;
        };
        if canonical.starts_with(root) {
            let _ = std::fs::remove_file(canonical);
        }
    }
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), JmError> {
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|err| JmError::Storage(format!("serialize {}: {err}", path.display())))?;
    storage::write_atomic(path, &bytes)
}

/// Scan the configured download root.
pub fn scan_library() -> Result<Vec<LibraryComic>, JmError> {
    let root = settings::Settings::load()?.download_root()?;
    Ok(scan(&root))
}

/// Scan an explicit root. Missing or corrupt manifests are skipped.
///
/// Results are cached in `<root>/library.json`; unchanged comics are reused
/// instead of walking every page file again.
#[must_use]
pub fn scan(root: &Path) -> Vec<LibraryComic> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };

    let mut cached = read_index(root);
    let mut index = Vec::new();
    let mut comics = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let path = entry.path();
        let key = entry.file_name().to_string_lossy().to_string();
        let signature = comic_signature(&path);
        let comic = match signature.as_ref().and_then(|signature| {
            cached
                .remove(&key)
                .filter(|cached| cached.signature == *signature)
        }) {
            Some(cached) => cached.comic,
            None => match scan_comic(&path) {
                Some(comic) => comic,
                None => continue,
            },
        };
        if let Some(signature) = signature {
            index.push(LibraryIndexEntry {
                key,
                signature,
                comic: comic.clone(),
            });
        }
        comics.push(comic);
    }
    comics.sort_by(|left, right| {
        right
            .updated_at
            .cmp(&left.updated_at)
            .then_with(|| left.name.cmp(&right.name))
    });
    write_index(root, &index);
    comics
}

#[derive(Debug, Serialize, Deserialize)]
struct LibraryIndex {
    version: u32,
    entries: Vec<LibraryIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LibraryIndexEntry {
    key: String,
    signature: String,
    comic: LibraryComic,
}

fn read_index(root: &Path) -> HashMap<String, LibraryIndexEntry> {
    let path = root.join(LIBRARY_INDEX);
    let Ok(bytes) = std::fs::read(&path) else {
        return HashMap::new();
    };
    let Ok(index) = serde_json::from_slice::<LibraryIndex>(&bytes) else {
        return HashMap::new();
    };
    if index.version != LIBRARY_INDEX_VERSION {
        return HashMap::new();
    }
    index
        .entries
        .into_iter()
        .map(|entry| (entry.key.clone(), entry))
        .collect()
}

fn write_index(root: &Path, entries: &[LibraryIndexEntry]) {
    let _guard = INDEX_WRITE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let index = LibraryIndex {
        version: LIBRARY_INDEX_VERSION,
        entries: entries.to_vec(),
    };
    let Ok(bytes) = serde_json::to_vec(&index) else {
        return;
    };
    if let Err(err) = storage::write_atomic(&root.join(LIBRARY_INDEX), &bytes) {
        tracing::warn!(%err, "failed to write library index");
    }
}

/// Cheap signature of everything the scan output depends on.
fn comic_signature(comic_dir: &Path) -> Option<String> {
    let manifest_path = comic_dir.join("comic.json");
    let manifest: ComicManifest = read_json(&manifest_path)?;
    let mut signature = String::new();
    for path in [comic_dir.to_path_buf(), manifest_path] {
        if let Ok(meta) = std::fs::metadata(&path) {
            signature.push_str(&format!("{}:{};", modified_nanos(&meta), meta.len()));
        }
    }
    for chapter in &manifest.chapters {
        let chapter_dir = comic_dir.join(chapter.id.to_string());
        for path in [chapter_dir.clone(), chapter_dir.join("chapter.json")] {
            if let Ok(meta) = std::fs::metadata(&path) {
                signature.push_str(&format!("{}:{};", modified_nanos(&meta), meta.len()));
            } else {
                signature.push('-');
            }
        }
    }
    Some(signature)
}

fn modified_nanos(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_nanos())
}

fn scan_comic(comic_dir: &Path) -> Option<LibraryComic> {
    let manifest: ComicManifest = read_json(&comic_dir.join("comic.json"))?;
    let mut chapters = Vec::with_capacity(manifest.chapters.len());
    let mut pages = 0u32;
    let mut downloaded_pages = 0u32;
    let mut bytes = 0u64;

    for entry in manifest.chapters {
        let chapter_dir = comic_dir.join(entry.id.to_string());
        let (entry, chapter_bytes) = merge_chapter(entry, &chapter_dir);
        pages = pages.saturating_add(entry.pages);
        downloaded_pages = downloaded_pages.saturating_add(entry.downloaded.min(entry.pages));
        bytes = bytes.saturating_add(chapter_bytes);
        chapters.push(LibraryChapter {
            chapter_id: entry.id,
            title: entry.title,
            pages: entry.pages,
            downloaded: entry.downloaded,
            completed: entry.completed,
            updated_at: entry.updated_at,
            path: chapter_dir,
        });
    }

    Some(LibraryComic {
        comic_id: manifest.id,
        name: manifest.name,
        cover_url: manifest.cover_url,
        chapters,
        pages,
        downloaded_pages,
        bytes,
        updated_at: manifest.updated_at,
        path: comic_dir.to_path_buf(),
        local_cover_path: Some(comic_dir.join(LIBRARY_COVER)).filter(|path| path.is_file()),
    })
}

fn merge_chapter(entry: ChapterManifestEntry, chapter_dir: &Path) -> (ChapterManifestEntry, u64) {
    let chapter: Option<ChapterManifest> = read_json(&chapter_dir.join("chapter.json"));
    let entry = match chapter {
        Some(chapter) => ChapterManifestEntry {
            id: chapter.chapter_id,
            title: chapter.title,
            pages: chapter.pages,
            downloaded: chapter.downloaded,
            completed: chapter.completed,
            updated_at: chapter.updated_at,
        },
        None => entry,
    };
    let bytes = directory_size(chapter_dir);
    (entry, bytes)
}

/// Read a chapter manifest directly from the configured download root.
pub fn local_chapter(comic_id: i64, chapter_id: i64) -> Option<LocalChapter> {
    let root = settings::Settings::load().ok()?.download_root().ok()?;
    load_local_chapter(&root, comic_id, chapter_id)
}

/// Read a chapter manifest from an explicit root.
#[must_use]
pub fn load_local_chapter(root: &Path, comic_id: i64, chapter_id: i64) -> Option<LocalChapter> {
    let path = root
        .join(comic_id.to_string())
        .join(chapter_id.to_string())
        .join("chapter.json");
    let chapter: ChapterManifest = read_json(&path)?;
    Some(LocalChapter {
        comic_id: chapter.comic_id,
        chapter_id: chapter.chapter_id,
        title: chapter.title,
        images: chapter.images,
        completed: chapter.completed,
    })
}

/// Resolve a downloaded page path from the configured download root.
pub fn local_page_path(
    comic_id: i64,
    chapter_id: i64,
    index: usize,
    filename: &str,
) -> Option<PathBuf> {
    let root = settings::Settings::load().ok()?.download_root().ok()?;
    find_local_page(&root, comic_id, chapter_id, index, filename)
}

/// Resolve a downloaded page path from an explicit root.
#[must_use]
pub fn find_local_page(
    root: &Path,
    comic_id: i64,
    chapter_id: i64,
    index: usize,
    filename: &str,
) -> Option<PathBuf> {
    let chapter_dir = root.join(comic_id.to_string()).join(chapter_id.to_string());
    if !chapter_dir.is_dir() {
        return None;
    }

    let source = load_local_chapter(root, comic_id, chapter_id)
        .and_then(|chapter| chapter.images.get(index).cloned())
        .unwrap_or_else(|| filename.to_owned());
    let extension = if source.to_ascii_lowercase().ends_with(".gif") {
        "gif"
    } else {
        "jpg"
    };
    let path = chapter_dir.join(format!("{:04}.{extension}", index + 1));
    path.is_file().then_some(path)
}

/// Path of the cached cover for one comic.
#[must_use]
pub fn cover_path(root: &Path, comic_id: i64) -> PathBuf {
    root.join(comic_id.to_string()).join(LIBRARY_COVER)
}

/// Store cover bytes next to the comic manifest.
pub fn save_cover(root: &Path, comic_id: i64, bytes: &[u8]) -> Result<PathBuf, JmError> {
    let path = cover_path(root, comic_id);
    let parent = path
        .parent()
        .ok_or_else(|| JmError::Storage("cover path has no parent".to_owned()))?;
    std::fs::create_dir_all(parent).map_err(|err| JmError::Storage(err.to_string()))?;
    storage::write_atomic(&path, bytes)?;
    Ok(path)
}

/// Cover URL recorded in the comic manifest.
#[must_use]
pub fn comic_cover_url(root: &Path, comic_id: i64) -> Option<String> {
    let manifest: ComicManifest = read_json(&root.join(comic_id.to_string()).join("comic.json"))?;
    (!manifest.cover_url.is_empty()).then_some(manifest.cover_url)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(value) => Some(value),
        Err(err) => {
            tracing::warn!(path = %path.display(), %err, "library manifest is invalid");
            None
        }
    }
}

fn remove_dir_if_exists(path: &Path) -> Result<(), JmError> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(JmError::Storage(err.to_string())),
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn directory_size(directory: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            total = total.saturating_add(directory_size(&path));
        } else if file_type.is_file()
            && let Ok(metadata) = entry.metadata()
        {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::{ChapterManifest, ComicManifest};

    fn write_json(path: &Path, value: &impl serde::Serialize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    }

    fn fixture(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("m18c-library-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn scan_reads_comic_and_chapter_manifests() {
        let root = fixture("scan");
        let comic_dir = root.join("7");
        let chapter_dir = comic_dir.join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        std::fs::write(chapter_dir.join("0001.jpg"), vec![0u8; 128]).unwrap();
        write_json(
            &comic_dir.join("comic.json"),
            &ComicManifest {
                version: 1,
                id: 7,
                name: "Comic".to_owned(),
                cover_url: "cover".to_owned(),
                chapters: vec![ChapterManifestEntry {
                    id: 8,
                    title: "Chapter".to_owned(),
                    pages: 2,
                    downloaded: 1,
                    completed: false,
                    updated_at: 10,
                }],
                updated_at: 10,
            },
        );
        write_json(
            &chapter_dir.join("chapter.json"),
            &ChapterManifest {
                version: 1,
                comic_id: 7,
                chapter_id: 8,
                title: "Chapter from manifest".to_owned(),
                pages: 2,
                downloaded: 1,
                completed: false,
                images: vec!["00001.webp".to_owned(), "00002.webp".to_owned()],
                exports: Default::default(),
                updated_at: 20,
            },
        );

        let comics = scan(&root);
        assert_eq!(comics.len(), 1);
        assert_eq!(comics[0].name, "Comic");
        assert_eq!(comics[0].chapters.len(), 1);
        assert_eq!(comics[0].chapters[0].title, "Chapter from manifest");
        assert_eq!(comics[0].downloaded_pages, 1);
        assert!(comics[0].bytes >= 128);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn scan_writes_index_and_invalidates_changed_manifests() {
        let root = fixture("index");
        let comic_dir = root.join("7");
        let chapter_dir = comic_dir.join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        std::fs::write(chapter_dir.join("0001.jpg"), vec![0u8; 32]).unwrap();
        let manifest = ComicManifest {
            version: 1,
            id: 7,
            name: "Comic".to_owned(),
            cover_url: "cover".to_owned(),
            chapters: vec![ChapterManifestEntry {
                id: 8,
                title: "Chapter".to_owned(),
                pages: 1,
                downloaded: 1,
                completed: true,
                updated_at: 10,
            }],
            updated_at: 10,
        };
        write_json(&comic_dir.join("comic.json"), &manifest);
        write_json(
            &chapter_dir.join("chapter.json"),
            &ChapterManifest {
                version: 1,
                comic_id: 7,
                chapter_id: 8,
                title: "Chapter".to_owned(),
                pages: 1,
                downloaded: 1,
                completed: true,
                images: vec!["00001.webp".to_owned()],
                exports: Default::default(),
                updated_at: 10,
            },
        );

        let first = scan(&root);
        assert_eq!(first.len(), 1);
        assert!(root.join(LIBRARY_INDEX).is_file());

        let second = scan(&root);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].name, "Comic");

        let changed = ComicManifest {
            name: "Comic renamed".to_owned(),
            ..manifest
        };
        write_json(&comic_dir.join("comic.json"), &changed);
        let third = scan(&root);
        assert_eq!(third.len(), 1);
        assert_eq!(third[0].name, "Comic renamed");

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn corrupt_manifest_is_skipped() {
        let root = fixture("corrupt");
        let comic_dir = root.join("9");
        std::fs::create_dir_all(&comic_dir).unwrap();
        std::fs::write(comic_dir.join("comic.json"), b"not json").unwrap();

        assert!(scan(&root).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn delete_chapters_updates_manifest_and_keeps_exports() {
        let root = fixture("delete-chapters");
        let comic_dir = root.join("7");
        let first = comic_dir.join("8");
        let second = comic_dir.join("9");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(first.join("0001.jpg"), vec![0u8; 32]).unwrap();

        let export_dir = root.join("exports").join("Comic");
        std::fs::create_dir_all(&export_dir).unwrap();
        let export = export_dir.join("8 - One.cbz");
        std::fs::write(&export, b"cbz").unwrap();

        write_json(
            &comic_dir.join("comic.json"),
            &ComicManifest {
                version: 1,
                id: 7,
                name: "Comic".to_owned(),
                cover_url: String::new(),
                chapters: vec![
                    ChapterManifestEntry {
                        id: 8,
                        title: "One".to_owned(),
                        pages: 1,
                        downloaded: 1,
                        completed: true,
                        updated_at: 1,
                    },
                    ChapterManifestEntry {
                        id: 9,
                        title: "Two".to_owned(),
                        pages: 1,
                        downloaded: 1,
                        completed: true,
                        updated_at: 1,
                    },
                ],
                updated_at: 1,
            },
        );
        let mut chapter = ChapterManifest {
            version: 1,
            comic_id: 7,
            chapter_id: 8,
            title: "One".to_owned(),
            pages: 1,
            downloaded: 1,
            completed: true,
            images: vec!["00001.webp".to_owned()],
            exports: Default::default(),
            updated_at: 1,
        };
        chapter.exports.cbz = Some(export.to_string_lossy().to_string());
        write_json(&first.join("chapter.json"), &chapter);

        let report = delete_chapters_from(&root, 7, &[8], false).unwrap();
        assert_eq!(report.chapters, 1);
        assert_eq!(report.comics, 0);
        assert!(!first.exists());
        assert!(second.exists());
        assert!(export.exists());

        let manifest: ComicManifest = read_json(&comic_dir.join("comic.json")).unwrap();
        assert_eq!(manifest.chapters.len(), 1);
        assert_eq!(manifest.chapters[0].id, 9);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn delete_comic_can_remove_exports() {
        let root = fixture("delete-comic");
        let comic_dir = root.join("7");
        let chapter_dir = comic_dir.join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();

        let export_dir = root.join("exports").join("Comic");
        std::fs::create_dir_all(&export_dir).unwrap();
        let export = export_dir.join("8 - One.pdf");
        std::fs::write(&export, b"pdf").unwrap();

        write_json(
            &comic_dir.join("comic.json"),
            &ComicManifest {
                version: 1,
                id: 7,
                name: "Comic".to_owned(),
                cover_url: String::new(),
                chapters: vec![ChapterManifestEntry {
                    id: 8,
                    title: "One".to_owned(),
                    pages: 1,
                    downloaded: 1,
                    completed: true,
                    updated_at: 1,
                }],
                updated_at: 1,
            },
        );
        let mut chapter = ChapterManifest {
            version: 1,
            comic_id: 7,
            chapter_id: 8,
            title: "One".to_owned(),
            pages: 1,
            downloaded: 1,
            completed: true,
            images: vec!["00001.webp".to_owned()],
            exports: Default::default(),
            updated_at: 1,
        };
        chapter.exports.pdf = Some(export.to_string_lossy().to_string());
        write_json(&chapter_dir.join("chapter.json"), &chapter);

        let report = delete_comics_from(&root, &[7], true).unwrap();
        assert_eq!(report.comics, 1);
        assert_eq!(report.chapters, 1);
        assert!(!comic_dir.exists());
        assert!(!export.exists());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn local_page_resolves_gif_and_jpg() {
        let root = fixture("pages");
        let chapter_dir = root.join("7").join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        std::fs::write(chapter_dir.join("0001.jpg"), b"jpg").unwrap();
        std::fs::write(chapter_dir.join("0002.gif"), b"gif").unwrap();

        assert_eq!(
            find_local_page(&root, 7, 8, 0, "00001.webp"),
            Some(chapter_dir.join("0001.jpg"))
        );
        assert_eq!(
            find_local_page(&root, 7, 8, 1, "00002.gif"),
            Some(chapter_dir.join("0002.gif"))
        );
        assert_eq!(find_local_page(&root, 7, 8, 2, "00003.webp"), None);

        let _ = std::fs::remove_dir_all(root);
    }
}
