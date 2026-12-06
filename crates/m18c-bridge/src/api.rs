//! Public bridge API consumed by Flutter through `flutter_rust_bridge`.

use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use crate::frb_generated::StreamSink;
use m18c_domain::SearchSort;
use m18c_infra::JmClient;
use m18c_infra::download::{ChapterDownloadRequest, DownloadManager};

/// Lightweight progress event used by the Phase 0 integration spike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoProgress {
    pub current: u32,
    pub total: u32,
    pub message: String,
}

/// One comic in the Flutter search list.
#[derive(Debug, Clone)]
pub struct SearchComicDto {
    pub id: i64,
    pub name: String,
    pub author: String,
    pub category: String,
    pub category_sub: String,
    pub cover_url: String,
}

/// One page of search results.
#[derive(Debug, Clone)]
pub struct SearchPageDto {
    pub keyword: String,
    pub total: i64,
    pub comics: Vec<SearchComicDto>,
}

/// One chapter in the Flutter detail page.
#[derive(Debug, Clone)]
pub struct ChapterDto {
    pub id: i64,
    pub title: String,
    pub order: i64,
}

/// Full comic detail for the Flutter detail page.
#[derive(Debug, Clone)]
pub struct ComicDetailDto {
    pub id: i64,
    pub name: String,
    pub author: Vec<String>,
    pub tags: Vec<String>,
    pub description: String,
    pub cover_url: String,
    pub chapters: Vec<ChapterDto>,
}

/// Chapter metadata for the reader.
#[derive(Debug, Clone)]
pub struct ReaderChapterDto {
    pub id: i64,
    pub title: String,
    pub images: Vec<String>,
}

/// One decoded, un-scrambled page.
#[derive(Debug, Clone)]
pub struct PageImageDto {
    pub bytes: Vec<u8>,
    pub mime: String,
}

/// Logged-in user profile.
#[derive(Debug, Clone)]
pub struct UserProfileDto {
    pub uid: String,
    pub username: String,
    pub photo_url: String,
}

/// Reading progress for one chapter.
#[derive(Debug, Clone)]
pub struct ReadingProgressDto {
    pub chapter_id: i64,
    pub comic_id: i64,
    pub page: u32,
    pub total: u32,
    pub updated_at: u64,
}

/// One chapter download job shown in Flutter.
#[derive(Debug, Clone)]
pub struct DownloadJobDto {
    pub id: i64,
    pub comic_id: i64,
    pub comic_name: String,
    pub chapter_id: i64,
    pub chapter_title: String,
    pub downloaded: u32,
    pub total: u32,
    pub status: String,
    pub error: String,
    pub output_dir: String,
    pub updated_at: u64,
}

/// Snapshot pushed on the download event stream.
#[derive(Debug, Clone)]
pub struct DownloadEventDto {
    pub jobs: Vec<DownloadJobDto>,
    pub revision: u32,
}

static CLIENT: OnceLock<Result<Arc<JmClient>, String>> = OnceLock::new();

fn client() -> anyhow::Result<&'static Arc<JmClient>> {
    let client =
        CLIENT.get_or_init(|| JmClient::new().map(Arc::new).map_err(|err| err.to_string()));
    client
        .as_ref()
        .map_err(|err| anyhow::anyhow!("failed to initialize jm client: {err}"))
}

/// Returns the shared Rust version string.
#[must_use]
pub fn core_version() -> String {
    m18c_app::domain::VERSION.to_owned()
}

/// Simple round-trip used to verify the bridge.
#[must_use]
pub fn greet(name: String) -> String {
    format!("Hello, {name}! — from Rust {}", core_version())
}

/// Async round-trip used to verify async support.
pub async fn echo_async(value: String) -> String {
    value
}

/// Fails on purpose, to verify Rust -> Dart error mapping.
pub fn fail_demo() -> anyhow::Result<()> {
    anyhow::bail!("this is an intentional bridge error")
}

/// Search comics by keyword.
///
/// Runs on a FRB worker thread; the underlying client owns a Tokio runtime.
pub fn search_comics(keyword: String, page: u32, sort: String) -> anyhow::Result<SearchPageDto> {
    let sort = SearchSort::parse(&sort)
        .ok_or_else(|| anyhow::anyhow!("invalid sort: {sort} (latest|views|pictures|likes)"))?;
    let page = client()?.search(&keyword, page, sort)?;

    Ok(SearchPageDto {
        keyword: page.keyword,
        total: page.total,
        comics: page
            .comics
            .into_iter()
            .map(|comic| SearchComicDto {
                id: comic.id.get(),
                name: comic.name,
                author: comic.author,
                category: comic.category,
                category_sub: comic.category_sub,
                cover_url: comic.cover_url,
            })
            .collect(),
    })
}

/// Log in and keep the session cookie in the shared client.
pub fn login(username: String, password: String) -> anyhow::Result<UserProfileDto> {
    let profile = client()?.login(&username, &password)?;
    Ok(UserProfileDto {
        uid: profile.uid,
        username: profile.username,
        photo_url: profile.photo_url,
    })
}

/// Fetch comic detail including the chapter list.
pub fn get_comic(id: i64) -> anyhow::Result<ComicDetailDto> {
    let comic = client()?.get_comic(id)?;
    Ok(ComicDetailDto {
        id: comic.id.get(),
        name: comic.name,
        author: comic.author,
        tags: comic.tags,
        description: comic.description,
        cover_url: comic.cover_url,
        chapters: comic
            .chapters
            .into_iter()
            .map(|chapter| ChapterDto {
                id: chapter.id.get(),
                title: chapter.title,
                order: chapter.order,
            })
            .collect(),
    })
}

/// Initialize Rust storage roots. Call once after `RustLib.init()`.
pub fn init_storage(data_dir: String, cache_dir: String) -> anyhow::Result<()> {
    m18c_infra::storage::init(data_dir.into(), cache_dir.into())?;
    Ok(())
}

/// Return a cached display page path, fetching/unscrambling if needed.
pub fn get_page_path(chapter_id: i64, filename: String) -> anyhow::Result<String> {
    let path = m18c_infra::page_cache::get_page_path(client()?.as_ref(), chapter_id, &filename)?;
    Ok(path.to_string_lossy().to_string())
}

/// Cancellable page load used by the reader.
///
/// Returns `null` when the request was cancelled.
pub fn get_page_path_cancellable(
    request_id: i64,
    chapter_id: i64,
    filename: String,
) -> anyhow::Result<Option<String>> {
    let path = m18c_infra::page_cache::get_page_path_cancellable(
        client()?.as_ref(),
        request_id,
        chapter_id,
        &filename,
    )?;
    Ok(path.map(|path| path.to_string_lossy().to_string()))
}

/// Cancel an in-flight page load. Unknown ids are a no-op.
pub fn cancel_page_load(request_id: i64) {
    m18c_infra::page_cache::cancel_page_load(request_id);
}

/// Read the saved page for a chapter.
pub fn get_reading_progress(chapter_id: i64) -> anyhow::Result<Option<ReadingProgressDto>> {
    let progress = m18c_infra::reading::load(chapter_id)?;
    Ok(progress.map(|progress| ReadingProgressDto {
        chapter_id: progress.chapter_id,
        comic_id: progress.comic_id,
        page: progress.page,
        total: progress.total,
        updated_at: progress.updated_at,
    }))
}

/// Save the current page for a chapter.
pub fn save_reading_progress(
    chapter_id: i64,
    comic_id: i64,
    page: u32,
    total: u32,
) -> anyhow::Result<()> {
    m18c_infra::reading::save(m18c_infra::reading::ReadingProgress {
        chapter_id,
        comic_id,
        page,
        total,
        updated_at: 0,
    })?;
    Ok(())
}

/// Fetch chapter metadata and ordered image names.
pub fn get_chapter(id: i64) -> anyhow::Result<ReaderChapterDto> {
    let chapter = client()?.get_chapter(id)?;
    Ok(ReaderChapterDto {
        id: chapter.id.get(),
        title: chapter.title,
        images: chapter.images,
    })
}

/// Fetch and un-scramble one page, ready for `Image.memory`.
pub fn get_page(chapter_id: i64, filename: String) -> anyhow::Result<PageImageDto> {
    let page = client()?.get_page(chapter_id, &filename)?;
    Ok(PageImageDto {
        bytes: page.bytes,
        mime: page.mime,
    })
}

/// Queue one chapter download. Returns the existing job when it is already
/// queued or downloaded.
pub fn enqueue_chapter_download(
    comic_id: i64,
    comic_name: String,
    cover_url: String,
    chapter_id: i64,
    chapter_title: String,
) -> anyhow::Result<i64> {
    let request = ChapterDownloadRequest {
        comic_id,
        comic_name,
        cover_url,
        chapter_id,
        chapter_title,
    };
    let id = DownloadManager::global().enqueue(Arc::clone(client()?), request, None)?;
    Ok(id)
}

/// Queue every chapter of a comic, or just the ids in `chapter_ids`.
pub fn enqueue_comic_download(comic_id: i64, chapter_ids: Vec<i64>) -> anyhow::Result<Vec<i64>> {
    let client = Arc::clone(client()?);
    let comic = client.get_comic(comic_id)?;
    let manager = DownloadManager::global();
    let mut jobs = Vec::new();

    for chapter in comic.chapters {
        let chapter_id = chapter.id.get();
        if !chapter_ids.is_empty() && !chapter_ids.contains(&chapter_id) {
            continue;
        }
        let request = ChapterDownloadRequest {
            comic_id,
            comic_name: comic.name.clone(),
            cover_url: comic.cover_url.clone(),
            chapter_id,
            chapter_title: chapter.title,
        };
        jobs.push(manager.enqueue(Arc::clone(&client), request, None)?);
    }

    Ok(jobs)
}

/// Current download queue snapshot.
#[must_use]
pub fn list_downloads() -> Vec<DownloadJobDto> {
    DownloadManager::global()
        .list()
        .into_iter()
        .map(download_job_dto)
        .collect()
}

/// Pause a queued or running download.
pub fn pause_download(id: i64) -> bool {
    DownloadManager::global().pause(id)
}

/// Resume a paused download, or retry a failed one.
pub fn resume_download(id: i64) -> bool {
    DownloadManager::global().resume(id)
}

/// Remove a download and its partial files.
pub fn remove_download(id: i64) -> bool {
    DownloadManager::global().remove(id)
}

/// Push download snapshots to Flutter whenever progress or state changes.
pub fn download_events(sink: StreamSink<DownloadEventDto>) {
    thread::spawn(move || {
        let mut revision = 0u32;
        let mut last_signature: Option<String> = None;
        loop {
            let jobs = list_downloads();
            let signature = jobs
                .iter()
                .map(|job| {
                    format!(
                        "{}:{}:{}:{}:{}",
                        job.id, job.status, job.downloaded, job.total, job.error
                    )
                })
                .collect::<Vec<_>>()
                .join("|");

            if last_signature.as_deref() != Some(signature.as_str()) {
                revision = revision.wrapping_add(1);
                if sink.add(DownloadEventDto { jobs, revision }).is_err() {
                    // Dart cancelled the subscription.
                    return;
                }
                last_signature = Some(signature);
            }
            thread::sleep(Duration::from_millis(400));
        }
    });
}

fn download_job_dto(job: m18c_infra::download::DownloadJob) -> DownloadJobDto {
    DownloadJobDto {
        id: job.id,
        comic_id: job.comic_id,
        comic_name: job.comic_name,
        chapter_id: job.chapter_id,
        chapter_title: job.chapter_title,
        downloaded: job.downloaded,
        total: job.total,
        status: job.status.as_str().to_owned(),
        error: job.error,
        output_dir: job.output_dir.to_string_lossy().to_string(),
        updated_at: job.updated_at,
    }
}

/// Emits progress events on a background thread.
///
/// The stream is used by the Flutter shell to validate event delivery and
/// cancellation behavior before the real download engine lands.
pub fn demo_progress(total: u32, sink: StreamSink<DemoProgress>) {
    thread::spawn(move || {
        for current in 0..=total {
            let last = current == total;
            let message = if last {
                "done".to_owned()
            } else {
                format!("step {current}/{total}")
            };
            if sink
                .add(DemoProgress {
                    current,
                    total,
                    message,
                })
                .is_err()
            {
                // Dart side cancelled the subscription.
                return;
            }
            thread::sleep(Duration::from_millis(250));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greet_contains_version() {
        let text = greet("m18c".to_owned());
        assert!(text.contains("m18c"));
        assert!(text.contains(core_version().as_str()));
    }

    #[test]
    fn invalid_sort_is_rejected() {
        assert!(search_comics("test".to_owned(), 1, "nope".to_owned()).is_err());
    }
}
