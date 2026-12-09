//! Public bridge API consumed by Flutter through `flutter_rust_bridge`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

/// One page of a discovery feed (rankings or serialization updates).
#[derive(Debug, Clone)]
pub struct ComicFeedPageDto {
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
    pub related: Vec<SearchComicDto>,
    pub is_favorite: bool,
}

/// One folder in the account favorites.
#[derive(Debug, Clone)]
pub struct FavoriteFolderDto {
    pub id: i64,
    pub name: String,
    pub count: u32,
}

/// One page of account favorites.
#[derive(Debug, Clone)]
pub struct FavoritePageDto {
    pub total: i64,
    pub count: i64,
    pub comics: Vec<SearchComicDto>,
    pub folders: Vec<FavoriteFolderDto>,
}

/// Weekly category.
#[derive(Debug, Clone)]
pub struct WeeklyCategoryDto {
    pub id: String,
    pub title: String,
    pub time: String,
}

/// Weekly content type.
#[derive(Debug, Clone)]
pub struct WeeklyTypeDto {
    pub id: String,
    pub title: String,
}

/// One home recommendation shelf.
#[derive(Debug, Clone)]
pub struct PromoteSectionDto {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub comics: Vec<SearchComicDto>,
}

#[derive(Debug, Clone)]
pub struct PromotePageDto {
    pub total: i64,
    pub comics: Vec<SearchComicDto>,
}

/// Weekly info from the public `/week` endpoint.
#[derive(Debug, Clone)]
pub struct WeeklyInfoDto {
    pub categories: Vec<WeeklyCategoryDto>,
    pub types: Vec<WeeklyTypeDto>,
}

/// Weekly list from the public `/week/filter` endpoint.
#[derive(Debug, Clone)]
pub struct WeeklyListDto {
    pub total: i64,
    pub comics: Vec<SearchComicDto>,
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
    pub comic_name: String,
    pub cover_url: String,
    pub chapter_title: String,
}

/// One local bookmark.
#[derive(Debug, Clone)]
pub struct BookmarkDto {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub page: u32,
    pub comic_name: String,
    pub chapter_title: String,
    pub cover_url: String,
    pub created_at: u64,
}

/// One recent search keyword.
#[derive(Debug, Clone)]
pub struct SearchHistoryDto {
    pub keyword: String,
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
    pub bytes: u64,
    pub speed_bps: u64,
    pub eta_secs: u32,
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

/// UI settings shared with Flutter.
#[derive(Debug, Clone)]
pub struct UiSettingsDto {
    pub theme_mode: String,
    pub color_mode: String,
    pub seed_color: String,
    pub language: String,
}

/// Network settings shared with Flutter.
#[derive(Debug, Clone)]
pub struct NetworkSettingsDto {
    pub proxy_mode: String,
    pub proxy_url: String,
    pub mirror_mode: String,
    pub mirrors: Vec<String>,
    pub timeout_secs: u32,
}

/// Download settings shared with Flutter.
#[derive(Debug, Clone)]
pub struct DownloadSettingsDto {
    pub root: String,
    pub active_chapters: u32,
    pub page_workers: u32,
    pub auto_resume: bool,
    pub retry_attempts: u32,
    pub retry_base_ms: u32,
    pub page_interval_ms: u32,
    pub background_service: bool,
}

/// Export settings shared with Flutter.
#[derive(Debug, Clone)]
pub struct ExportSettingsDto {
    pub skip_mode: String,
}

/// Cache settings shared with Flutter.
#[derive(Debug, Clone)]
pub struct CacheSettingsDto {
    pub page_cache_max_mb: u32,
}

/// Reader settings shared with Flutter.
#[derive(Debug, Clone)]
pub struct ReaderSettingsDto {
    pub mode: String,
    pub direction: String,
    pub background: String,
    pub tap_zones: bool,
    pub double_tap_zoom: bool,
    pub keep_screen_on: bool,
    pub auto_next: bool,
    pub page_gap: bool,
}

/// Per-surface comic list layout preferences.
#[derive(Debug, Clone, Copy)]
pub struct LayoutSettingsDto {
    pub home: u32,
    pub search: u32,
    pub favorites: u32,
    pub weekly: u32,
    pub library: u32,
    pub related: u32,
}

/// Full settings document.
#[derive(Debug, Clone)]
pub struct SettingsDto {
    pub ui: UiSettingsDto,
    pub network: NetworkSettingsDto,
    pub download: DownloadSettingsDto,
    pub cache: CacheSettingsDto,
    pub export: ExportSettingsDto,
    pub reader: ReaderSettingsDto,
    pub layout: LayoutSettingsDto,
}

/// Page cache usage.
#[derive(Debug, Clone, Copy)]
pub struct CacheStatsDto {
    pub files: u64,
    pub bytes: u64,
}

/// One downloaded chapter in the local library.
#[derive(Debug, Clone)]
pub struct LibraryChapterDto {
    pub chapter_id: i64,
    pub title: String,
    pub pages: u32,
    pub downloaded: u32,
    pub completed: bool,
    pub updated_at: u64,
    pub path: String,
}

/// One downloaded comic in the local library.
#[derive(Debug, Clone)]
pub struct LibraryComicDto {
    pub comic_id: i64,
    pub name: String,
    pub cover_url: String,
    pub chapters: Vec<LibraryChapterDto>,
    pub pages: u32,
    pub downloaded_pages: u32,
    pub bytes: u64,
    pub updated_at: u64,
    pub path: String,
    pub local_cover_path: Option<String>,
}

/// One comic in a favorites download plan.
#[derive(Debug, Clone)]
pub struct FavoritePlanComicDto {
    pub comic_id: i64,
    pub name: String,
    pub total_chapters: u32,
    pub existing_chapters: u32,
    pub new_chapters: u32,
}

/// Result of checking a favorites folder against the local library.
#[derive(Debug, Clone)]
pub struct FavoriteDownloadPlanDto {
    pub token: i64,
    pub total_comics: u32,
    pub total_chapters: u32,
    pub existing_chapters: u32,
    pub new_chapters: u32,
    pub comics: Vec<FavoritePlanComicDto>,
}

/// Result of queueing a prepared favorites download plan.
#[derive(Debug, Clone, Copy, Default)]
pub struct FavoriteDownloadResultDto {
    pub queued: u32,
    pub skipped: u32,
}

/// Result of checking downloaded comics for newly released chapters.
#[derive(Debug, Clone, Copy, Default)]
pub struct LibraryUpdateDto {
    pub checked: u32,
    pub comics: u32,
    pub queued_chapters: u32,
    pub errors: u32,
}

/// One cover written to the offline cache.
#[derive(Debug, Clone)]
pub struct LibraryCoverDto {
    pub comic_id: i64,
    pub path: String,
}

/// Result of deleting local library content.
#[derive(Debug, Clone, Copy)]
pub struct DeleteReportDto {
    pub chapters: u32,
    pub comics: u32,
    pub bytes: u64,
}

/// One file in `<download root>/exports`.
#[derive(Debug, Clone)]
pub struct ExportFileDto {
    pub name: String,
    pub relative_path: String,
    pub path: String,
    pub format: String,
    pub bytes: u64,
    pub updated_at: u64,
}

/// Current export directory and files.
#[derive(Debug, Clone)]
pub struct ExportListDto {
    pub root: String,
    pub files: Vec<ExportFileDto>,
}

/// One exported CBZ file.
#[derive(Debug, Clone)]
pub struct ExportReportDto {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub title: String,
    pub path: String,
    pub format: String,
    pub pages: u32,
    pub bytes: u64,
    pub skipped: bool,
}

/// One chapter that could not be exported.
#[derive(Debug, Clone)]
pub struct ExportFailureDto {
    pub chapter_id: i64,
    pub error: String,
}

/// Comic-level export result.
#[derive(Debug, Clone)]
pub struct ComicExportDto {
    pub reports: Vec<ExportReportDto>,
    pub failures: Vec<ExportFailureDto>,
}

impl From<&m18c_infra::settings::Settings> for SettingsDto {
    fn from(settings: &m18c_infra::settings::Settings) -> Self {
        Self {
            ui: UiSettingsDto {
                theme_mode: settings.ui.theme_mode.clone(),
                color_mode: settings.ui.color_mode.clone(),
                seed_color: settings.ui.seed_color.clone(),
                language: settings.ui.language.clone(),
            },
            network: NetworkSettingsDto {
                proxy_mode: settings.network.proxy_mode.clone(),
                proxy_url: settings.network.proxy_url.clone(),
                mirror_mode: settings.network.mirror_mode.clone(),
                mirrors: settings.network.mirrors.clone(),
                timeout_secs: settings.network.timeout_secs,
            },
            download: DownloadSettingsDto {
                root: settings.download.root.clone(),
                active_chapters: settings.download.active_chapters,
                page_workers: settings.download.page_workers,
                auto_resume: settings.download.auto_resume,
                retry_attempts: settings.download.retry_attempts,
                retry_base_ms: settings.download.retry_base_ms,
                page_interval_ms: settings.download.page_interval_ms,
                background_service: settings.download.background_service,
            },
            cache: CacheSettingsDto {
                page_cache_max_mb: settings.cache.page_cache_max_mb,
            },
            export: ExportSettingsDto {
                skip_mode: settings.export.skip_mode.clone(),
            },
            reader: ReaderSettingsDto {
                mode: settings.reader.mode.clone(),
                direction: settings.reader.direction.clone(),
                background: settings.reader.background.clone(),
                tap_zones: settings.reader.tap_zones,
                double_tap_zoom: settings.reader.double_tap_zoom,
                keep_screen_on: settings.reader.keep_screen_on,
                auto_next: settings.reader.auto_next,
                page_gap: settings.reader.page_gap,
            },
            layout: LayoutSettingsDto {
                home: settings.layout.home,
                search: settings.layout.search,
                favorites: settings.layout.favorites,
                weekly: settings.layout.weekly,
                library: settings.layout.library,
                related: settings.layout.related,
            },
        }
    }
}

fn settings_from_dto(dto: SettingsDto) -> m18c_infra::settings::Settings {
    m18c_infra::settings::Settings {
        version: 2,
        ui: m18c_infra::settings::UiSettings {
            theme_mode: dto.ui.theme_mode,
            color_mode: dto.ui.color_mode,
            seed_color: dto.ui.seed_color,
            language: dto.ui.language,
        },
        network: m18c_infra::settings::NetworkSettings {
            proxy_mode: dto.network.proxy_mode,
            proxy_url: dto.network.proxy_url,
            mirror_mode: dto.network.mirror_mode,
            mirrors: dto.network.mirrors,
            timeout_secs: dto.network.timeout_secs,
        },
        download: m18c_infra::settings::DownloadSettings {
            root: dto.download.root,
            active_chapters: dto.download.active_chapters,
            page_workers: dto.download.page_workers,
            auto_resume: dto.download.auto_resume,
            retry_attempts: dto.download.retry_attempts,
            retry_base_ms: dto.download.retry_base_ms,
            page_interval_ms: dto.download.page_interval_ms,
            background_service: dto.download.background_service,
        },
        cache: m18c_infra::settings::CacheSettings {
            page_cache_max_mb: dto.cache.page_cache_max_mb,
        },
        export: m18c_infra::settings::ExportSettings {
            skip_mode: dto.export.skip_mode,
        },
        reader: m18c_infra::settings::ReaderSettings {
            mode: dto.reader.mode,
            direction: dto.reader.direction,
            background: dto.reader.background,
            tap_zones: dto.reader.tap_zones,
            double_tap_zoom: dto.reader.double_tap_zoom,
            keep_screen_on: dto.reader.keep_screen_on,
            auto_next: dto.reader.auto_next,
            page_gap: dto.reader.page_gap,
        },
        layout: m18c_infra::settings::LayoutSettings {
            home: dto.layout.home,
            search: dto.layout.search,
            favorites: dto.layout.favorites,
            weekly: dto.layout.weekly,
            library: dto.layout.library,
            related: dto.layout.related,
        },
    }
}

static CLIENT: OnceLock<Mutex<Option<Arc<JmClient>>>> = OnceLock::new();

fn client_cell() -> &'static Mutex<Option<Arc<JmClient>>> {
    CLIENT.get_or_init(|| Mutex::new(None))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn build_client() -> anyhow::Result<Arc<JmClient>> {
    let settings = m18c_infra::settings::Settings::load()?;
    build_client_with(&settings)
}

fn build_client_with(settings: &m18c_infra::settings::Settings) -> anyhow::Result<Arc<JmClient>> {
    let mut config = settings.client_config();
    if let Ok(Some(session)) = m18c_infra::session::load() {
        config.session_mirror = Some(session.mirror.clone()).filter(|mirror| !mirror.is_empty());
        config.session_cookie_headers = session.cookie_headers;
        config.session_cookies = session.cookies;
    }
    Ok(Arc::new(JmClient::new_with_config(config)?))
}

fn client() -> anyhow::Result<Arc<JmClient>> {
    let mut guard = client_cell().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(client) = guard.as_ref() {
        return Ok(Arc::clone(client));
    }
    let client = build_client()?;
    *guard = Some(Arc::clone(&client));
    Ok(client)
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

/// Log in and persist the session cookies.
pub fn login(username: String, password: String) -> anyhow::Result<UserProfileDto> {
    let session = client()?.login_session(&username, &password)?;
    m18c_infra::session::save(&m18c_infra::session::StoredSession {
        uid: session.profile.uid.clone(),
        username: session.profile.username.clone(),
        photo_url: session.profile.photo_url.clone(),
        cookies: session.cookies,
        cookie_headers: session.cookie_headers,
        mirror: session.mirror,
        updated_at: now_unix(),
    })?;
    Ok(UserProfileDto {
        uid: session.profile.uid,
        username: session.profile.username,
        photo_url: session.profile.photo_url,
    })
}

/// Return the persisted account profile, if any.
#[must_use]
pub fn get_current_user() -> Option<UserProfileDto> {
    m18c_infra::session::load()
        .ok()
        .flatten()
        .map(|session| UserProfileDto {
            uid: session.uid,
            username: session.username,
            photo_url: session.photo_url,
        })
}

/// Clear the persisted session and rebuild the HTTP client without cookies.
pub fn logout() -> anyhow::Result<()> {
    m18c_infra::session::clear()?;
    let client = build_client()?;
    let mut guard = client_cell().lock().unwrap_or_else(PoisonError::into_inner);
    *guard = Some(client);
    Ok(())
}

/// Fetch one page of account favorites.
pub fn favorite_page(page: u32, sort: String, folder_id: i64) -> anyhow::Result<FavoritePageDto> {
    let page = client()?.favorite_page(page, &sort, folder_id)?;
    Ok(FavoritePageDto {
        total: page.total,
        count: page.count,
        comics: page.comics.into_iter().map(search_comic_dto).collect(),
        folders: page
            .folders
            .into_iter()
            .map(|folder| FavoriteFolderDto {
                id: folder.id,
                name: folder.name,
                count: folder.count,
            })
            .collect(),
    })
}

/// Toggle favorite state for a comic.
pub fn toggle_favorite(comic_id: i64) -> anyhow::Result<()> {
    client()?.toggle_favorite(comic_id)?;
    Ok(())
}

/// Public weekly info.
pub fn weekly_info() -> anyhow::Result<WeeklyInfoDto> {
    let info = client()?.weekly_info()?;
    Ok(WeeklyInfoDto {
        categories: info
            .categories
            .into_iter()
            .map(|item| WeeklyCategoryDto {
                id: item.id,
                title: item.title,
                time: item.time,
            })
            .collect(),
        types: info
            .types
            .into_iter()
            .map(|item| WeeklyTypeDto {
                id: item.id,
                title: item.title,
            })
            .collect(),
    })
}

/// Public weekly list.
pub fn weekly_list(category_id: String, kind: String) -> anyhow::Result<WeeklyListDto> {
    let page = client()?.weekly_list(&category_id, &kind)?;
    Ok(WeeklyListDto {
        total: page.total,
        comics: page.comics.into_iter().map(search_comic_dto).collect(),
    })
}

/// Public home recommendation shelves.
pub fn promote_home() -> anyhow::Result<Vec<PromoteSectionDto>> {
    Ok(client()?
        .promote_home()?
        .into_iter()
        .map(|section| PromoteSectionDto {
            id: section.id,
            title: section.title,
            kind: section.kind,
            comics: section.comics.into_iter().map(search_comic_dto).collect(),
        })
        .collect())
}

/// Public latest album list.
pub fn latest_comics(page: u32) -> anyhow::Result<Vec<SearchComicDto>> {
    Ok(client()?
        .latest_comics(page)?
        .into_iter()
        .map(search_comic_dto)
        .collect())
}

/// Day/week/month rankings. `period` is `day`, `week` or `month`.
pub fn ranking_comics(period: String, page: u32) -> anyhow::Result<ComicFeedPageDto> {
    let result = client()?.ranking_comics(&period, page)?;
    Ok(ComicFeedPageDto {
        total: result.total,
        comics: result.comics.into_iter().map(search_comic_dto).collect(),
    })
}

/// Weekday serialization updates. `date` is 0 (all) or 1..=7 (Mon..Sun).
pub fn serialization_comics(date: u32, page: u32) -> anyhow::Result<ComicFeedPageDto> {
    let result = client()?.serialization_comics(date, page)?;
    Ok(ComicFeedPageDto {
        total: result.total,
        comics: result.comics.into_iter().map(search_comic_dto).collect(),
    })
}

/// More albums from one home promote shelf.
pub fn promote_list(section_id: String, page: u32) -> anyhow::Result<PromotePageDto> {
    let result = client()?.promote_list(&section_id, page)?;
    Ok(PromotePageDto {
        total: result.total,
        comics: result.comics.into_iter().map(search_comic_dto).collect(),
    })
}

struct StoredFavoritePlan {
    token: i64,
    skipped: u32,
    requests: Vec<ChapterDownloadRequest>,
}

static FAVORITE_PLAN: OnceLock<Mutex<Option<StoredFavoritePlan>>> = OnceLock::new();
static FAVORITE_PLAN_ID: AtomicI64 = AtomicI64::new(1);

fn favorite_plan_slot() -> &'static Mutex<Option<StoredFavoritePlan>> {
    FAVORITE_PLAN.get_or_init(|| Mutex::new(None))
}

/// Inspect all favorites and compare them with the local library without
/// enqueueing anything. The returned token is used by
/// [`queue_favorites_download`].
pub fn plan_favorites_download(folder_id: i64) -> anyhow::Result<FavoriteDownloadPlanDto> {
    let client = client()?;
    let root = m18c_infra::settings::Settings::load()?.download_root()?;
    let library = m18c_infra::library::scan(&root);
    let mut existing = HashSet::new();
    for comic in &library {
        for chapter in &comic.chapters {
            if chapter.completed {
                existing.insert((comic.comic_id, chapter.chapter_id));
            }
        }
    }

    let mut page = 1u32;
    let mut total_comics = 0u32;
    let mut total_chapters = 0u32;
    let mut existing_chapters = 0u32;
    let mut new_chapters = 0u32;
    let mut comics = Vec::new();
    let mut requests = Vec::new();

    loop {
        let favorites = client.favorite_page(page, "mr", folder_id)?;
        if favorites.comics.is_empty() {
            break;
        }
        for item in &favorites.comics {
            let comic = client.get_comic(item.id.get())?;
            total_comics = total_comics.saturating_add(1);
            let mut comic_existing = 0u32;
            let mut comic_new = 0u32;
            for chapter in comic.chapters {
                let chapter_id = chapter.id.get();
                total_chapters = total_chapters.saturating_add(1);
                if existing.contains(&(comic.id.get(), chapter_id)) {
                    comic_existing = comic_existing.saturating_add(1);
                    existing_chapters = existing_chapters.saturating_add(1);
                    continue;
                }
                comic_new = comic_new.saturating_add(1);
                new_chapters = new_chapters.saturating_add(1);
                requests.push(ChapterDownloadRequest {
                    comic_id: comic.id.get(),
                    comic_name: comic.name.clone(),
                    cover_url: comic.cover_url.clone(),
                    chapter_id,
                    chapter_title: chapter.title,
                });
            }
            comics.push(FavoritePlanComicDto {
                comic_id: comic.id.get(),
                name: comic.name,
                total_chapters: comic_existing.saturating_add(comic_new),
                existing_chapters: comic_existing,
                new_chapters: comic_new,
            });
        }
        if i64::from(page) * 20 >= favorites.total {
            break;
        }
        page += 1;
    }

    let token = FAVORITE_PLAN_ID.fetch_add(1, Ordering::SeqCst);
    let plan = StoredFavoritePlan {
        token,
        skipped: existing_chapters,
        requests,
    };
    *favorite_plan_slot()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(plan);

    Ok(FavoriteDownloadPlanDto {
        token,
        total_comics,
        total_chapters,
        existing_chapters,
        new_chapters,
        comics,
    })
}

/// Queue the chapters prepared by [`plan_favorites_download`].
pub fn queue_favorites_download(token: i64) -> anyhow::Result<FavoriteDownloadResultDto> {
    let plan = favorite_plan_slot()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .filter(|plan| plan.token == token)
        .ok_or_else(|| anyhow::anyhow!("favorites download plan is no longer available"))?;
    let client = client()?;
    let manager = DownloadManager::global();
    let mut queued = 0u32;
    for request in plan.requests {
        manager.enqueue(Arc::clone(&client), request, None)?;
        queued = queued.saturating_add(1);
    }
    Ok(FavoriteDownloadResultDto {
        queued,
        skipped: plan.skipped,
    })
}

/// Enqueue every downloaded-missing chapter from the account favorites.
///
/// This is kept for callers that only need the queued count.
pub fn download_all_favorites(folder_id: i64) -> anyhow::Result<u32> {
    let plan = plan_favorites_download(folder_id)?;
    Ok(queue_favorites_download(plan.token)?.queued)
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
        related: comic.related.into_iter().map(search_comic_dto).collect(),
        is_favorite: comic.is_favorite,
    })
}

/// Related albums, with a same-author fallback when the album has none.
pub fn get_related_comics(comic_id: i64) -> anyhow::Result<Vec<SearchComicDto>> {
    Ok(client()?
        .related_comics(comic_id)?
        .into_iter()
        .map(search_comic_dto)
        .collect())
}

fn search_comic_dto(comic: m18c_domain::SearchComic) -> SearchComicDto {
    SearchComicDto {
        id: comic.id.get(),
        name: comic.name,
        author: comic.author,
        category: comic.category,
        category_sub: comic.category_sub,
        cover_url: comic.cover_url,
    }
}

/// Initialize Rust storage roots. Call once after `RustLib.init()`.
pub fn init_storage(data_dir: String, cache_dir: String) -> anyhow::Result<()> {
    m18c_infra::storage::init(data_dir.into(), cache_dir.into())?;
    Ok(())
}

/// Load settings, apply cache limits, restore the download queue and warm the
/// shared HTTP client. Call after [`init_storage`].
pub fn initialize_app() -> anyhow::Result<()> {
    let settings = m18c_infra::settings::Settings::load()?;
    m18c_infra::page_cache::set_limit_mb(settings.cache.page_cache_max_mb);
    let manager = DownloadManager::global();
    manager.configure(
        settings.download.active_chapters,
        settings.download.page_workers,
        settings.download.retry_attempts,
        settings.download.retry_base_ms,
        settings.download.page_interval_ms,
    );
    manager.restore(client()?)?;
    Ok(())
}

/// Current persisted settings.
pub fn load_settings() -> anyhow::Result<SettingsDto> {
    let settings = m18c_infra::settings::Settings::load()?;
    Ok(SettingsDto::from(&settings))
}

/// Save settings and apply the parts that can change at runtime.
pub fn save_settings(settings: SettingsDto) -> anyhow::Result<()> {
    let mut settings = settings_from_dto(settings);
    settings.normalize();

    let network_changed = m18c_infra::settings::Settings::load()
        .map(|current| current.network != settings.network)
        .unwrap_or(true);
    // Build first so an invalid proxy URL is rejected before we persist it.
    let next_client = network_changed
        .then(|| build_client_with(&settings))
        .transpose()?;

    settings.save()?;
    DownloadManager::global().configure(
        settings.download.active_chapters,
        settings.download.page_workers,
        settings.download.retry_attempts,
        settings.download.retry_base_ms,
        settings.download.page_interval_ms,
    );
    if let Some(client) = next_client {
        let mut guard = client_cell().lock().unwrap_or_else(PoisonError::into_inner);
        *guard = Some(client);
    }
    Ok(())
}

/// Save only reader preferences. Does not rebuild the HTTP client.
pub fn save_reader_settings(reader: ReaderSettingsDto) -> anyhow::Result<()> {
    let mut settings = m18c_infra::settings::Settings::load()?;
    settings.reader = m18c_infra::settings::ReaderSettings {
        mode: reader.mode,
        direction: reader.direction,
        background: reader.background,
        tap_zones: reader.tap_zones,
        double_tap_zoom: reader.double_tap_zoom,
        keep_screen_on: reader.keep_screen_on,
        auto_next: reader.auto_next,
        page_gap: reader.page_gap,
    };
    settings.save()?;
    Ok(())
}

/// Open a file or folder with the OS default handler (desktop).
pub fn open_path(path: String) -> anyhow::Result<()> {
    m18c_infra::platform::open_path(std::path::Path::new(&path))?;
    Ok(())
}

/// Resolved download root (settings override or the default).
pub fn get_download_root() -> anyhow::Result<String> {
    let settings = m18c_infra::settings::Settings::load()?;
    Ok(settings.download_root()?.to_string_lossy().to_string())
}

/// Current page cache usage.
pub fn get_cache_stats() -> anyhow::Result<CacheStatsDto> {
    let stats = m18c_infra::page_cache::stats()?;
    Ok(CacheStatsDto {
        files: stats.files,
        bytes: stats.bytes,
    })
}

/// Clear cached reader pages and return the freed number of bytes.
pub fn clear_page_cache() -> anyhow::Result<u64> {
    Ok(m18c_infra::page_cache::clear()?)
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
pub fn get_reading_progress(
    comic_id: i64,
    chapter_id: i64,
) -> anyhow::Result<Option<ReadingProgressDto>> {
    let progress = m18c_infra::reading::load(comic_id, chapter_id)?;
    Ok(progress.map(reading_progress_dto))
}

/// Save the current page for a chapter, keeping display metadata for history.
pub fn save_reading_progress(
    chapter_id: i64,
    comic_id: i64,
    page: u32,
    total: u32,
    comic_name: Option<String>,
    cover_url: Option<String>,
    chapter_title: Option<String>,
) -> anyhow::Result<()> {
    m18c_infra::reading::save(m18c_infra::reading::ReadingProgress {
        chapter_id,
        comic_id,
        page,
        total,
        updated_at: 0,
        comic_name: comic_name.unwrap_or_default(),
        cover_url: cover_url.unwrap_or_default(),
        chapter_title: chapter_title.unwrap_or_default(),
    })?;
    Ok(())
}

/// Most recently read chapters, newest first.
pub fn list_reading_history(limit: u32) -> anyhow::Result<Vec<ReadingProgressDto>> {
    Ok(m18c_infra::reading::list(limit)?
        .into_iter()
        .map(reading_progress_dto)
        .collect())
}

/// Remove one reading history entry.
pub fn remove_reading_history(comic_id: i64, chapter_id: i64) -> anyhow::Result<bool> {
    Ok(m18c_infra::reading::remove(comic_id, chapter_id)?)
}

/// Add or refresh a local bookmark.
pub fn add_bookmark(
    comic_id: i64,
    chapter_id: i64,
    page: u32,
    comic_name: String,
    chapter_title: String,
    cover_url: String,
) -> anyhow::Result<()> {
    m18c_infra::bookmarks::add(m18c_infra::bookmarks::Bookmark {
        comic_id,
        chapter_id,
        page,
        comic_name,
        chapter_title,
        cover_url,
        created_at: 0,
    })?;
    Ok(())
}

/// List local bookmarks, newest first.
pub fn list_bookmarks() -> anyhow::Result<Vec<BookmarkDto>> {
    Ok(m18c_infra::bookmarks::list()?
        .into_iter()
        .map(|bookmark| BookmarkDto {
            comic_id: bookmark.comic_id,
            chapter_id: bookmark.chapter_id,
            page: bookmark.page,
            comic_name: bookmark.comic_name,
            chapter_title: bookmark.chapter_title,
            cover_url: bookmark.cover_url,
            created_at: bookmark.created_at,
        })
        .collect())
}

/// Remove one local bookmark.
pub fn remove_bookmark(comic_id: i64, chapter_id: i64, page: u32) -> anyhow::Result<bool> {
    Ok(m18c_infra::bookmarks::remove(comic_id, chapter_id, page)?)
}

/// Remove all local bookmarks.
pub fn clear_bookmarks() -> anyhow::Result<()> {
    m18c_infra::bookmarks::clear()?;
    Ok(())
}

/// Record a comic detail visit in reading history.
pub fn record_comic_view(
    comic_id: i64,
    comic_name: String,
    cover_url: String,
) -> anyhow::Result<()> {
    m18c_infra::reading::record_comic_view(comic_id, comic_name, cover_url)?;
    Ok(())
}

/// Clear all reading history.
pub fn clear_reading_history() -> anyhow::Result<()> {
    m18c_infra::reading::clear()?;
    Ok(())
}

fn reading_progress_dto(progress: m18c_infra::reading::ReadingProgress) -> ReadingProgressDto {
    ReadingProgressDto {
        chapter_id: progress.chapter_id,
        comic_id: progress.comic_id,
        page: progress.page,
        total: progress.total,
        updated_at: progress.updated_at,
        comic_name: progress.comic_name,
        cover_url: progress.cover_url,
        chapter_title: progress.chapter_title,
    }
}

/// Record a successful search keyword.
pub fn record_search(keyword: String) -> anyhow::Result<()> {
    m18c_infra::search_history::record(&keyword)?;
    Ok(())
}

/// Recent search keywords, newest first.
pub fn list_search_history(limit: u32) -> anyhow::Result<Vec<SearchHistoryDto>> {
    Ok(m18c_infra::search_history::list(limit)?
        .into_iter()
        .map(|entry| SearchHistoryDto {
            keyword: entry.keyword,
            updated_at: entry.updated_at,
        })
        .collect())
}

/// Remove one recent search keyword.
pub fn remove_search_history(keyword: String) -> anyhow::Result<bool> {
    Ok(m18c_infra::search_history::remove(&keyword)?)
}

/// Clear recent search keywords.
pub fn clear_search_history() -> anyhow::Result<()> {
    m18c_infra::search_history::clear()?;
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

/// Chapter metadata for reading: prefer the downloaded manifest, then online.
pub fn get_chapter_for_reading(comic_id: i64, chapter_id: i64) -> anyhow::Result<ReaderChapterDto> {
    if let Some(local) = m18c_infra::library::local_chapter(comic_id, chapter_id) {
        return Ok(ReaderChapterDto {
            id: local.chapter_id,
            title: local.title,
            images: local.images,
        });
    }

    let chapter = client()?.get_chapter(chapter_id)?;
    Ok(ReaderChapterDto {
        id: chapter.id.get(),
        title: chapter.title,
        images: chapter.images,
    })
}

/// Return a downloaded page path when the chapter is available locally.
#[must_use]
pub fn get_local_page_path(
    comic_id: i64,
    chapter_id: i64,
    index: u32,
    filename: String,
) -> Option<String> {
    let index = usize::try_from(index).ok()?;
    m18c_infra::library::local_page_path(comic_id, chapter_id, index, &filename)
        .map(|path| path.to_string_lossy().to_string())
}

/// Scan the configured download root for downloaded comics.
pub fn scan_library() -> anyhow::Result<Vec<LibraryComicDto>> {
    let comics = m18c_infra::library::scan_library()?;
    Ok(comics.into_iter().map(library_comic_dto).collect())
}

/// Find chapters that exist online but are missing locally, then queue them.
pub fn check_library_updates(comic_ids: Vec<i64>) -> anyhow::Result<LibraryUpdateDto> {
    let root = m18c_infra::settings::Settings::load()?.download_root()?;
    let targets: HashSet<i64> = comic_ids.into_iter().filter(|id| *id > 0).collect();
    let local = m18c_infra::library::scan(&root);
    let client = client()?;
    let manager = DownloadManager::global();
    let mut report = LibraryUpdateDto::default();

    for comic in local
        .iter()
        .filter(|comic| targets.is_empty() || targets.contains(&comic.comic_id))
    {
        report.checked = report.checked.saturating_add(1);
        let detail = match client.get_comic(comic.comic_id) {
            Ok(detail) => detail,
            Err(_) => {
                report.errors = report.errors.saturating_add(1);
                continue;
            }
        };
        let local_ids: HashSet<i64> = comic.chapters.iter().map(|ch| ch.chapter_id).collect();
        let mut queued = 0u32;
        for chapter in detail.chapters {
            let chapter_id = chapter.id.get();
            if local_ids.contains(&chapter_id) {
                continue;
            }
            let request = ChapterDownloadRequest {
                comic_id: comic.comic_id,
                comic_name: detail.name.clone(),
                cover_url: detail.cover_url.clone(),
                chapter_id,
                chapter_title: chapter.title,
            };
            match manager.enqueue(Arc::clone(&client), request, None) {
                Ok(_) => queued = queued.saturating_add(1),
                Err(_) => report.errors = report.errors.saturating_add(1),
            }
        }
        if queued > 0 {
            report.comics = report.comics.saturating_add(1);
            report.queued_chapters = report.queued_chapters.saturating_add(queued);
        }
    }

    Ok(report)
}

/// Download missing covers into `<download root>/<comic id>/cover.jpg`.
pub fn cache_library_covers(comic_ids: Vec<i64>) -> anyhow::Result<Vec<LibraryCoverDto>> {
    let root = m18c_infra::settings::Settings::load()?.download_root()?;
    let mut seen = HashSet::new();
    let mut covers = Vec::new();
    let mut http: Option<Arc<JmClient>> = None;

    for comic_id in comic_ids.into_iter().filter(|id| *id > 0) {
        if !seen.insert(comic_id) {
            continue;
        }
        let path = m18c_infra::library::cover_path(&root, comic_id);
        if path.is_file() {
            covers.push(LibraryCoverDto {
                comic_id,
                path: path.to_string_lossy().to_string(),
            });
            continue;
        }
        let Some(url) = m18c_infra::library::comic_cover_url(&root, comic_id) else {
            continue;
        };
        let client = match http.as_ref() {
            Some(client) => Arc::clone(client),
            None => {
                let created = client()?;
                http = Some(Arc::clone(&created));
                created
            }
        };
        let Ok(bytes) = client.fetch_cover(&url) else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        if let Ok(path) = m18c_infra::library::save_cover(&root, comic_id, &bytes) {
            covers.push(LibraryCoverDto {
                comic_id,
                path: path.to_string_lossy().to_string(),
            });
        }
    }

    Ok(covers)
}

/// Delete selected chapters from a downloaded comic.
pub fn delete_library_chapters(
    comic_id: i64,
    chapter_ids: Vec<i64>,
    delete_exports: bool,
) -> anyhow::Result<DeleteReportDto> {
    let report = m18c_infra::library::delete_chapters(comic_id, &chapter_ids, delete_exports)?;
    Ok(delete_report_dto(report))
}

/// Delete downloaded comics.
pub fn delete_library_comics(
    comic_ids: Vec<i64>,
    delete_exports: bool,
) -> anyhow::Result<DeleteReportDto> {
    let report = m18c_infra::library::delete_comics(&comic_ids, delete_exports)?;
    Ok(delete_report_dto(report))
}

fn delete_report_dto(report: m18c_infra::library::DeleteReport) -> DeleteReportDto {
    DeleteReportDto {
        chapters: report.chapters,
        comics: report.comics,
        bytes: report.bytes,
    }
}

fn library_comic_dto(comic: m18c_infra::library::LibraryComic) -> LibraryComicDto {
    LibraryComicDto {
        comic_id: comic.comic_id,
        name: comic.name,
        cover_url: comic.cover_url,
        pages: comic.pages,
        downloaded_pages: comic.downloaded_pages,
        bytes: comic.bytes,
        updated_at: comic.updated_at,
        path: comic.path.to_string_lossy().to_string(),
        local_cover_path: comic
            .local_cover_path
            .map(|path| path.to_string_lossy().to_string()),
        chapters: comic
            .chapters
            .into_iter()
            .map(|chapter| LibraryChapterDto {
                chapter_id: chapter.chapter_id,
                title: chapter.title,
                pages: chapter.pages,
                downloaded: chapter.downloaded,
                completed: chapter.completed,
                updated_at: chapter.updated_at,
                path: chapter.path.to_string_lossy().to_string(),
            })
            .collect(),
    }
}

/// Export one downloaded chapter. `format` is `cbz` or `pdf`.
pub fn export_chapter(
    comic_id: i64,
    chapter_id: i64,
    format: String,
    skip_existing: bool,
) -> anyhow::Result<ExportReportDto> {
    let format = export_format(&format)?;
    let report =
        m18c_infra::export::export_chapter(comic_id, chapter_id, format, None, skip_existing)?;
    Ok(export_report_dto(report))
}

/// Export all downloaded chapters of a comic, or only `chapter_ids`.
pub fn export_comic(
    comic_id: i64,
    chapter_ids: Vec<i64>,
    format: String,
    skip_existing: bool,
) -> anyhow::Result<ComicExportDto> {
    let format = export_format(&format)?;
    let report =
        m18c_infra::export::export_comic(comic_id, &chapter_ids, format, None, skip_existing)?;
    Ok(ComicExportDto {
        reports: report.reports.into_iter().map(export_report_dto).collect(),
        failures: report
            .failures
            .into_iter()
            .map(|failure| ExportFailureDto {
                chapter_id: failure.chapter_id,
                error: failure.error,
            })
            .collect(),
    })
}

/// List CBZ/PDF files under `<download root>/exports`.
pub fn list_exports() -> anyhow::Result<ExportListDto> {
    let list = m18c_infra::export::list_exports()?;
    Ok(ExportListDto {
        root: list.root.to_string_lossy().to_string(),
        files: list
            .files
            .into_iter()
            .map(|file| ExportFileDto {
                name: file.name,
                relative_path: file.relative_path,
                path: file.path.to_string_lossy().to_string(),
                format: file.format,
                bytes: file.bytes,
                updated_at: file.updated_at,
            })
            .collect(),
    })
}

fn export_format(value: &str) -> anyhow::Result<m18c_infra::export::ExportFormat> {
    m18c_infra::export::ExportFormat::parse(value)
        .ok_or_else(|| anyhow::anyhow!("unsupported export format: {value} (cbz|pdf)"))
}

fn export_report_dto(report: m18c_infra::export::ExportReport) -> ExportReportDto {
    ExportReportDto {
        comic_id: report.comic_id,
        chapter_id: report.chapter_id,
        title: report.title,
        path: report.path.to_string_lossy().to_string(),
        format: report.format,
        pages: report.pages,
        bytes: report.bytes,
        skipped: report.skipped,
    }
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
    let id = DownloadManager::global().enqueue(client()?, request, None)?;
    Ok(id)
}

/// Queue every chapter of a comic, or just the ids in `chapter_ids`.
pub fn enqueue_comic_download(comic_id: i64, chapter_ids: Vec<i64>) -> anyhow::Result<Vec<i64>> {
    let client = client()?;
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

/// Remove a download. `delete_files` also deletes its partial chapter files.
pub fn remove_download(id: i64, delete_files: bool) -> bool {
    DownloadManager::global().remove_with_files(id, delete_files)
}

/// Pause several downloads, writing the queue snapshot once.
pub fn pause_downloads(ids: Vec<i64>) -> u32 {
    DownloadManager::global().pause_many(&ids)
}

/// Resume or retry several downloads, writing the queue snapshot once.
pub fn resume_downloads(ids: Vec<i64>) -> u32 {
    DownloadManager::global().resume_many(&ids)
}

/// Remove several downloads. `delete_files` also deletes their chapter files.
pub fn remove_downloads(ids: Vec<i64>, delete_files: bool) -> u32 {
    DownloadManager::global().remove_many_with_files(&ids, delete_files)
}

/// Push download snapshots to Flutter whenever progress or state changes.
pub fn download_events(sink: StreamSink<DownloadEventDto>) {
    thread::spawn(move || {
        let mut revision = 0u32;
        let mut last_signature: Option<String> = None;
        loop {
            let jobs = list_downloads();
            let any_running = jobs.iter().any(|job| job.status == "running");
            let signature = jobs
                .iter()
                .map(|job| {
                    format!(
                        "{}:{}:{}:{}:{}:{}:{}",
                        job.id,
                        job.status,
                        job.downloaded,
                        job.total,
                        job.bytes,
                        job.speed_bps / 16_384,
                        job.error
                    )
                })
                .collect::<Vec<_>>()
                .join("|");

            if any_running || last_signature.as_deref() != Some(signature.as_str()) {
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
        bytes: job.bytes,
        speed_bps: job.speed_bps,
        eta_secs: job.eta_secs,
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
