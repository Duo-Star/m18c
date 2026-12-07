//! CBZ export for downloaded chapters.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::download::{ChapterManifest, ComicManifest};
use crate::{JmError, settings};

/// Result of exporting one chapter.
#[derive(Debug, Clone)]
pub struct ExportReport {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub title: String,
    pub path: PathBuf,
    pub pages: u32,
    pub bytes: u64,
}

/// A chapter that could not be exported.
#[derive(Debug, Clone)]
pub struct ExportFailure {
    pub chapter_id: i64,
    pub error: String,
}

/// Comic-level export result.
#[derive(Debug, Clone)]
pub struct ComicExportReport {
    pub reports: Vec<ExportReport>,
    pub failures: Vec<ExportFailure>,
}

/// Export one downloaded chapter to `<download_root>/exports/...`.
pub fn export_chapter(
    comic_id: i64,
    chapter_id: i64,
    export_root: Option<&Path>,
) -> Result<ExportReport, JmError> {
    let source_root = settings::Settings::load()?.download_root()?;
    let base = export_root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| source_root.join("exports"));
    export_chapter_from(&source_root, &base, comic_id, chapter_id)
}

/// Export one chapter from an explicit download root.
pub fn export_chapter_from(
    source_root: &Path,
    export_root: &Path,
    comic_id: i64,
    chapter_id: i64,
) -> Result<ExportReport, JmError> {
    let comic_dir = source_root.join(comic_id.to_string());
    let chapter_dir = comic_dir.join(chapter_id.to_string());
    let chapter: ChapterManifest = read_json(&chapter_dir.join("chapter.json"))?;
    if chapter.images.is_empty() {
        return Err(JmError::Storage(format!(
            "chapter {chapter_id} has no page manifest"
        )));
    }

    let comic_name = read_json::<ComicManifest>(&comic_dir.join("comic.json"))
        .map(|comic| comic.name)
        .unwrap_or_else(|_| format!("Comic {comic_id}"));

    let mut pages = Vec::with_capacity(chapter.images.len());
    for (index, filename) in chapter.images.iter().enumerate() {
        let extension = if filename.to_ascii_lowercase().ends_with(".gif") {
            "gif"
        } else {
            "jpg"
        };
        let entry_name = format!("{:04}.{extension}", index + 1);
        let path = chapter_dir.join(&entry_name);
        if !path.is_file() {
            return Err(JmError::Storage(format!(
                "page {} is missing; finish the download first",
                index + 1
            )));
        }
        pages.push((entry_name, path));
    }

    let output_dir = export_root.join(sanitize_component(&comic_name));
    std::fs::create_dir_all(&output_dir).map_err(io_error)?;
    let file_name = format!(
        "{} - {}.cbz",
        chapter_id,
        sanitize_component(&chapter.title)
    );
    let output = output_dir.join(file_name);
    let temp = output.with_extension("cbz.tmp");

    {
        let file = File::create(&temp).map_err(io_error)?;
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o644);

        let comic_info = comic_info_xml(
            &comic_name,
            &chapter.title,
            chapter_id,
            chapter.images.len(),
        );
        zip.start_file("ComicInfo.xml", options)
            .map_err(zip_error)?;
        zip.write_all(comic_info.as_bytes()).map_err(io_error)?;

        for (name, path) in &pages {
            let bytes = std::fs::read(path).map_err(io_error)?;
            zip.start_file(name, options).map_err(zip_error)?;
            zip.write_all(&bytes).map_err(io_error)?;
        }
        zip.finish().map_err(zip_error)?;
    }

    if output.exists() {
        let _ = std::fs::remove_file(&output);
    }
    std::fs::rename(&temp, &output).map_err(io_error)?;
    let bytes = std::fs::metadata(&output).map_err(io_error)?.len();

    Ok(ExportReport {
        comic_id,
        chapter_id,
        title: chapter.title,
        path: output,
        pages: u32::try_from(chapter.images.len()).unwrap_or(u32::MAX),
        bytes,
    })
}

/// Export every downloaded chapter of a comic, or only `chapter_ids`.
pub fn export_comic(
    comic_id: i64,
    chapter_ids: &[i64],
    export_root: Option<&Path>,
) -> Result<ComicExportReport, JmError> {
    let source_root = settings::Settings::load()?.download_root()?;
    let base = export_root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| source_root.join("exports"));
    export_comic_from(&source_root, &base, comic_id, chapter_ids)
}

/// Comic export from explicit roots.
pub fn export_comic_from(
    source_root: &Path,
    export_root: &Path,
    comic_id: i64,
    chapter_ids: &[i64],
) -> Result<ComicExportReport, JmError> {
    let comic: ComicManifest =
        read_json(&source_root.join(comic_id.to_string()).join("comic.json"))?;
    let selected: Vec<i64> = comic
        .chapters
        .iter()
        .map(|chapter| chapter.id)
        .filter(|id| chapter_ids.is_empty() || chapter_ids.contains(id))
        .collect();

    let mut reports = Vec::new();
    let mut failures = Vec::new();
    for chapter_id in selected {
        match export_chapter_from(source_root, export_root, comic_id, chapter_id) {
            Ok(report) => reports.push(report),
            Err(err) => failures.push(ExportFailure {
                chapter_id,
                error: err.to_string(),
            }),
        }
    }

    Ok(ComicExportReport { reports, failures })
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, JmError> {
    let bytes = std::fs::read(path).map_err(io_error)?;
    serde_json::from_slice(&bytes)
        .map_err(|err| JmError::Storage(format!("invalid {}: {err}", path.display())))
}

fn comic_info_xml(series: &str, title: &str, number: i64, pages: usize) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <ComicInfo xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">\n\
         \x20 <Title>{}</Title>\n\
         \x20 <Series>{}</Series>\n\
         \x20 <Number>{number}</Number>\n\
         \x20 <PageCount>{pages}</PageCount>\n\
         </ComicInfo>\n",
        xml_escape(title),
        xml_escape(series),
    )
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn sanitize_component(value: &str) -> String {
    let mut output = String::new();
    for ch in value.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            output.push('_');
        } else {
            output.push(ch);
        }
    }
    let trimmed = output.trim().trim_matches('.').trim();
    let result: String = trimmed.chars().take(80).collect();
    if result.is_empty() {
        "untitled".to_owned()
    } else {
        result
    }
}

fn io_error(err: std::io::Error) -> JmError {
    JmError::Storage(err.to_string())
}

fn zip_error(err: zip::result::ZipError) -> JmError {
    JmError::Storage(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_removes_path_characters() {
        assert_eq!(sanitize_component("a/b:c*?"), "a_b_c__");
        assert_eq!(sanitize_component("   "), "untitled");
        assert_eq!(sanitize_component("正常标题"), "正常标题");
    }

    #[test]
    fn export_writes_cbz_with_comic_info() {
        let root = std::env::temp_dir().join(format!("m18c-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let source = root.join("source");
        let comic_dir = source.join("7");
        let chapter_dir = comic_dir.join("8");
        std::fs::create_dir_all(&chapter_dir).unwrap();
        std::fs::write(chapter_dir.join("0001.jpg"), b"page-one").unwrap();
        std::fs::write(chapter_dir.join("0002.jpg"), b"page-two").unwrap();
        std::fs::write(
            comic_dir.join("comic.json"),
            serde_json::to_vec(&ComicManifest {
                version: 1,
                id: 7,
                name: "Comic / Name".to_owned(),
                cover_url: String::new(),
                chapters: Vec::new(),
                updated_at: 1,
            })
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            chapter_dir.join("chapter.json"),
            serde_json::to_vec(&ChapterManifest {
                version: 1,
                comic_id: 7,
                chapter_id: 8,
                title: "Chapter <1>".to_owned(),
                pages: 2,
                downloaded: 2,
                completed: true,
                images: vec!["00001.webp".to_owned(), "00002.webp".to_owned()],
                updated_at: 1,
            })
            .unwrap(),
        )
        .unwrap();

        let report = export_chapter_from(&source, &root.join("out"), 7, 8).unwrap();
        assert_eq!(report.pages, 2);
        assert!(report.path.is_file());
        assert!(report.bytes > 0);

        let mut archive = zip::ZipArchive::new(File::open(&report.path).unwrap()).unwrap();
        let mut names: Vec<String> = archive.file_names().map(ToString::to_string).collect();
        names.sort();
        assert_eq!(names, vec!["0001.jpg", "0002.jpg", "ComicInfo.xml"]);
        let mut xml = String::new();
        use std::io::Read;
        archive
            .by_name("ComicInfo.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(xml.contains("Chapter &lt;1&gt;"));
        assert!(xml.contains("Comic / Name"));

        let _ = std::fs::remove_dir_all(root);
    }
}
