//! CBZ/PDF export for downloaded chapters.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::download::{ChapterManifest, ComicManifest, ExportState};
use crate::pdf::PdfChapter;
use crate::{JmError, settings, storage};

/// Output format for one export operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Cbz,
    Pdf,
}

impl ExportFormat {
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "cbz" => Some(Self::Cbz),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cbz => "cbz",
            Self::Pdf => "pdf",
        }
    }
}

/// Result of exporting one chapter.
#[derive(Debug, Clone)]
pub struct ExportReport {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub title: String,
    pub path: PathBuf,
    pub format: String,
    pub pages: u32,
    pub bytes: u64,
    pub skipped: bool,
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

/// One file in the export directory.
#[derive(Debug, Clone)]
pub struct ExportedFile {
    pub name: String,
    pub relative_path: String,
    pub path: PathBuf,
    pub format: String,
    pub bytes: u64,
    pub updated_at: u64,
}

/// Current export directory and its files.
#[derive(Debug, Clone)]
pub struct ExportList {
    pub root: PathBuf,
    pub files: Vec<ExportedFile>,
}

/// List exported CBZ/PDF files under `<download root>/exports`.
pub fn list_exports() -> Result<ExportList, JmError> {
    let root = settings::Settings::load()?.download_root()?.join("exports");
    let mut files = Vec::new();
    collect_export_files(&root, &root, &mut files)?;
    files.sort_by(|left, right| {
        right
            .updated_at
            .cmp(&left.updated_at)
            .then_with(|| left.relative_path.cmp(&right.relative_path))
    });
    Ok(ExportList { root, files })
}

fn collect_export_files(
    root: &Path,
    directory: &Path,
    files: &mut Vec<ExportedFile>,
) -> Result<(), JmError> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(io_error(err)),
    };
    for entry in entries {
        let entry = entry.map_err(io_error)?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(io_error)?;
        if file_type.is_dir() {
            collect_export_files(root, &path, files)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if extension != "cbz" && extension != "pdf" {
            continue;
        }
        let metadata = entry.metadata().map_err(io_error)?;
        let relative_path = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| relative_path.clone());
        files.push(ExportedFile {
            name,
            relative_path,
            path,
            format: extension,
            bytes: metadata.len(),
            updated_at: metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |value| value.as_secs()),
        });
    }
    Ok(())
}

/// Export one downloaded chapter using settings for the export root.
pub fn export_chapter(
    comic_id: i64,
    chapter_id: i64,
    format: ExportFormat,
    export_root: Option<&Path>,
    skip_existing: bool,
) -> Result<ExportReport, JmError> {
    let source_root = settings::Settings::load()?.download_root()?;
    let base = export_root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| source_root.join("exports"));
    export_chapter_from(
        &source_root,
        &base,
        comic_id,
        chapter_id,
        format,
        skip_existing,
    )
}

/// Export one chapter from explicit roots.
pub fn export_chapter_from(
    source_root: &Path,
    export_root: &Path,
    comic_id: i64,
    chapter_id: i64,
    format: ExportFormat,
    skip_existing: bool,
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
    let pages = collect_pages(&chapter_dir, &chapter.images)?;
    let page_count = u32::try_from(pages.len()).unwrap_or(u32::MAX);
    let output_dir = export_root.join(sanitize_component(&comic_name));
    std::fs::create_dir_all(&output_dir).map_err(io_error)?;
    let output = output_dir.join(format!(
        "{} - {}.{}",
        chapter_id,
        sanitize_component(&chapter.title),
        format.as_str()
    ));

    if skip_existing && output.is_file() {
        let bytes = std::fs::metadata(&output).map_err(io_error)?.len();
        return Ok(ExportReport {
            comic_id,
            chapter_id,
            title: chapter.title,
            path: output,
            format: format.as_str().to_owned(),
            pages: page_count,
            bytes,
            skipped: true,
        });
    }

    let temp = output.with_extension(format!("{}.tmp", format.as_str()));
    let bytes = match format {
        ExportFormat::Cbz => write_cbz(&temp, &comic_name, &chapter.title, chapter_id, &pages)?,
        ExportFormat::Pdf => crate::pdf::write_pdf(
            &temp,
            &chapter.title,
            &[PdfChapter {
                title: chapter.title.clone(),
                images: pages.iter().map(|(_, path)| path.clone()).collect(),
            }],
        )?,
    };
    replace_file(&temp, &output)?;
    record_export(&chapter_dir, format, &output)?;

    Ok(ExportReport {
        comic_id,
        chapter_id,
        title: chapter.title,
        path: output,
        format: format.as_str().to_owned(),
        pages: page_count,
        bytes,
        skipped: false,
    })
}

/// Export every downloaded chapter of a comic, or only `chapter_ids`.
pub fn export_comic(
    comic_id: i64,
    chapter_ids: &[i64],
    format: ExportFormat,
    export_root: Option<&Path>,
    skip_existing: bool,
) -> Result<ComicExportReport, JmError> {
    let source_root = settings::Settings::load()?.download_root()?;
    let base = export_root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| source_root.join("exports"));
    export_comic_from(
        &source_root,
        &base,
        comic_id,
        chapter_ids,
        format,
        skip_existing,
    )
}

/// Comic export from explicit roots.
pub fn export_comic_from(
    source_root: &Path,
    export_root: &Path,
    comic_id: i64,
    chapter_ids: &[i64],
    format: ExportFormat,
    skip_existing: bool,
) -> Result<ComicExportReport, JmError> {
    match format {
        ExportFormat::Cbz => export_comic_chapters(
            source_root,
            export_root,
            comic_id,
            chapter_ids,
            skip_existing,
        ),
        ExportFormat::Pdf => export_comic_pdf(
            source_root,
            export_root,
            comic_id,
            chapter_ids,
            skip_existing,
        ),
    }
}

fn export_comic_chapters(
    source_root: &Path,
    export_root: &Path,
    comic_id: i64,
    chapter_ids: &[i64],
    skip_existing: bool,
) -> Result<ComicExportReport, JmError> {
    let selected = selected_chapters(source_root, comic_id, chapter_ids)?;
    let mut reports = Vec::new();
    let mut failures = Vec::new();
    for chapter_id in selected {
        match export_chapter_from(
            source_root,
            export_root,
            comic_id,
            chapter_id,
            ExportFormat::Cbz,
            skip_existing,
        ) {
            Ok(report) => reports.push(report),
            Err(err) => failures.push(ExportFailure {
                chapter_id,
                error: err.to_string(),
            }),
        }
    }
    Ok(ComicExportReport { reports, failures })
}

fn export_comic_pdf(
    source_root: &Path,
    export_root: &Path,
    comic_id: i64,
    chapter_ids: &[i64],
    skip_existing: bool,
) -> Result<ComicExportReport, JmError> {
    let comic_dir = source_root.join(comic_id.to_string());
    let comic: ComicManifest = read_json(&comic_dir.join("comic.json"))?;
    let selected = selected_chapters(source_root, comic_id, chapter_ids)?;
    let output_dir = export_root.join(sanitize_component(&comic.name));
    std::fs::create_dir_all(&output_dir).map_err(io_error)?;
    let output = output_dir.join(format!(
        "{} - {}.pdf",
        comic_id,
        sanitize_component(&comic.name)
    ));

    if skip_existing && output.is_file() {
        let bytes = std::fs::metadata(&output).map_err(io_error)?.len();
        let mut reports = Vec::new();
        for chapter_id in selected {
            let chapter_dir = comic_dir.join(chapter_id.to_string());
            let chapter: ChapterManifest = read_json(&chapter_dir.join("chapter.json"))?;
            reports.push(ExportReport {
                comic_id,
                chapter_id,
                title: chapter.title,
                path: output.clone(),
                format: "pdf".to_owned(),
                pages: u32::try_from(chapter.images.len()).unwrap_or(u32::MAX),
                bytes,
                skipped: true,
            });
        }
        return Ok(ComicExportReport {
            reports,
            failures: Vec::new(),
        });
    }

    let mut pdf_chapters = Vec::new();
    let mut reports = Vec::new();
    let mut failures = Vec::new();
    for chapter_id in selected {
        let chapter_dir = comic_dir.join(chapter_id.to_string());
        let chapter: ChapterManifest = match read_json(&chapter_dir.join("chapter.json")) {
            Ok(chapter) => chapter,
            Err(err) => {
                failures.push(ExportFailure {
                    chapter_id,
                    error: err.to_string(),
                });
                continue;
            }
        };
        match collect_pages(&chapter_dir, &chapter.images) {
            Ok(pages) => {
                reports.push((
                    chapter_id,
                    chapter.title.clone(),
                    u32::try_from(pages.len()).unwrap_or(u32::MAX),
                ));
                pdf_chapters.push(PdfChapter {
                    title: chapter.title,
                    images: pages.iter().map(|(_, path)| path.clone()).collect(),
                });
            }
            Err(err) => failures.push(ExportFailure {
                chapter_id,
                error: err.to_string(),
            }),
        }
    }

    if pdf_chapters.is_empty() {
        return Ok(ComicExportReport {
            reports: Vec::new(),
            failures,
        });
    }

    let temp = output.with_extension("pdf.tmp");
    let bytes = crate::pdf::write_pdf(&temp, &comic.name, &pdf_chapters)?;
    replace_file(&temp, &output)?;

    let mut reports_out = Vec::new();
    for (chapter_id, title, pages) in reports {
        let chapter_dir = comic_dir.join(chapter_id.to_string());
        record_export(&chapter_dir, ExportFormat::Pdf, &output)?;
        reports_out.push(ExportReport {
            comic_id,
            chapter_id,
            title,
            path: output.clone(),
            format: "pdf".to_owned(),
            pages,
            bytes,
            skipped: false,
        });
    }

    Ok(ComicExportReport {
        reports: reports_out,
        failures,
    })
}

fn selected_chapters(
    source_root: &Path,
    comic_id: i64,
    chapter_ids: &[i64],
) -> Result<Vec<i64>, JmError> {
    let comic: ComicManifest =
        read_json(&source_root.join(comic_id.to_string()).join("comic.json"))?;
    Ok(comic
        .chapters
        .iter()
        .map(|chapter| chapter.id)
        .filter(|id| chapter_ids.is_empty() || chapter_ids.contains(id))
        .collect())
}

fn collect_pages(chapter_dir: &Path, images: &[String]) -> Result<Vec<(String, PathBuf)>, JmError> {
    let mut pages = Vec::with_capacity(images.len());
    for (index, filename) in images.iter().enumerate() {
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
    Ok(pages)
}

fn write_cbz(
    path: &Path,
    comic_name: &str,
    title: &str,
    chapter_id: i64,
    pages: &[(String, PathBuf)],
) -> Result<u64, JmError> {
    let file = File::create(path).map_err(io_error)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o644);

    let comic_info = comic_info_xml(comic_name, title, chapter_id, pages.len());
    zip.start_file("ComicInfo.xml", options)
        .map_err(zip_error)?;
    zip.write_all(comic_info.as_bytes()).map_err(io_error)?;

    for (name, page) in pages {
        let bytes = std::fs::read(page).map_err(io_error)?;
        zip.start_file(name, options).map_err(zip_error)?;
        zip.write_all(&bytes).map_err(io_error)?;
    }
    zip.finish().map_err(zip_error)?;
    Ok(std::fs::metadata(path).map_err(io_error)?.len())
}

fn record_export(chapter_dir: &Path, format: ExportFormat, output: &Path) -> Result<(), JmError> {
    let path = chapter_dir.join("chapter.json");
    let mut manifest: ChapterManifest = read_json(&path)?;
    let mut state = ExportState {
        cbz: manifest.exports.cbz.clone(),
        pdf: manifest.exports.pdf.clone(),
        updated_at: now_unix(),
    };
    let value = Some(output.to_string_lossy().to_string());
    match format {
        ExportFormat::Cbz => state.cbz = value,
        ExportFormat::Pdf => state.pdf = value,
    }
    manifest.exports = state;
    manifest.updated_at = now_unix();
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|err| JmError::Storage(format!("cannot encode chapter manifest: {err}")))?;
    storage::write_atomic(&path, &bytes)
}

fn replace_file(temp: &Path, output: &Path) -> Result<(), JmError> {
    if output.exists() {
        let _ = std::fs::remove_file(output);
    }
    std::fs::rename(temp, output).map_err(io_error)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, JmError> {
    let bytes = std::fs::read(path).map_err(io_error)?;
    serde_json::from_slice(&bytes)
        .map_err(|err| JmError::Storage(format!("invalid {}: {err}", path.display())))
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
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
    fn export_list_finds_cbz_and_pdf_files() {
        let root =
            std::env::temp_dir().join(format!("m18c-export-list-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let nested = root.join("Comic");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("one.cbz"), b"cbz").unwrap();
        std::fs::write(nested.join("two.pdf"), b"pdf").unwrap();
        std::fs::write(nested.join("ignore.txt"), b"text").unwrap();

        let mut files = Vec::new();
        collect_export_files(&root, &root, &mut files).unwrap();
        assert_eq!(files.len(), 2);
        let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        assert!(names.contains(&"one.cbz"));
        assert!(names.contains(&"two.pdf"));

        let _ = std::fs::remove_dir_all(root);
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
        write_manifest(&comic_dir, &chapter_dir);

        let report =
            export_chapter_from(&source, &root.join("out"), 7, 8, ExportFormat::Cbz, false)
                .unwrap();
        assert_eq!(report.pages, 2);
        assert!(!report.skipped);
        assert!(report.path.is_file());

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

        let manifest: ChapterManifest = read_json(&chapter_dir.join("chapter.json")).unwrap();
        assert!(manifest.exports.cbz.is_some());

        let skipped =
            export_chapter_from(&source, &root.join("out"), 7, 8, ExportFormat::Cbz, true).unwrap();
        assert!(skipped.skipped);

        let _ = std::fs::remove_dir_all(root);
    }

    fn write_manifest(comic_dir: &Path, chapter_dir: &Path) {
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
                exports: Default::default(),
                updated_at: 1,
            })
            .unwrap(),
        )
        .unwrap();
    }
}
