//! Local library scanning and offline reading helpers.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::download::{ChapterManifest, ChapterManifestEntry, ComicManifest};
use crate::{JmError, settings};

/// One downloaded comic.
#[derive(Debug, Clone)]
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
}

/// One chapter inside a downloaded comic.
#[derive(Debug, Clone)]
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

/// Scan the configured download root.
pub fn scan_library() -> Result<Vec<LibraryComic>, JmError> {
    let root = settings::Settings::load()?.download_root()?;
    Ok(scan(&root))
}

/// Scan an explicit root. Missing or corrupt manifests are skipped.
#[must_use]
pub fn scan(root: &Path) -> Vec<LibraryComic> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };

    let mut comics = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        if let Some(comic) = scan_comic(&entry.path()) {
            comics.push(comic);
        }
    }
    comics.sort_by(|left, right| {
        right
            .updated_at
            .cmp(&left.updated_at)
            .then_with(|| left.name.cmp(&right.name))
    });
    comics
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
    fn corrupt_manifest_is_skipped() {
        let root = fixture("corrupt");
        let comic_dir = root.join("9");
        std::fs::create_dir_all(&comic_dir).unwrap();
        std::fs::write(comic_dir.join("comic.json"), b"not json").unwrap();

        assert!(scan(&root).is_empty());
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
