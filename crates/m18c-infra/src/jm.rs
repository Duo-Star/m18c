//! jmcomic API client.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use m18c_domain::{
    ChapterDetail, ChapterId, ChapterSummary, ComicDetail, ComicId, SearchComic, SearchPage,
    SearchSort, UserProfile,
};
use reqwest::Url;
use reqwest::cookie::CookieStore;
use reqwest::header::HeaderValue;
use serde::Deserialize;

use crate::crypto::{decrypt_data, sign};

const APP_TOKEN_SECRET: &str = "18comicAPP";
const APP_DATA_SECRET: &str = "185Hcomic3PAPP7R";
const APP_VERSION: &str = "2.0.13";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";
const IMAGE_BASE: &str = "https://cdn-msp3.18comic.vip/media/albums";
const IMAGE_HOSTS: &[&str] = &["cdn-msp2.jmapiproxy2.cc", "cdn-msp3.18comic.vip"];
const REQUEST_TIMEOUT_SECS: u64 = 15;

/// Mirrors that have recently worked. Dead mirrors remain as fallbacks so a
/// single failure never makes search unusable.
pub const DEFAULT_MIRRORS: &[&str] = &[
    "www.cdnhth.net",
    "www.cdnbea.net",
    "www.cdnhth.cc",
    "www.cdnzack.cc",
    "www.cdn-mspjmapiproxy.xyz",
];

/// Proxy behaviour for the HTTP client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyMode {
    /// Use the operating system / environment proxy.
    System,
    /// Ignore every proxy.
    Direct,
    /// Use this proxy for all requests.
    Custom(String),
}

/// Runtime configuration for [`JmClient`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JmClientConfig {
    /// Empty means [`DEFAULT_MIRRORS`].
    pub mirrors: Vec<String>,
    pub proxy: ProxyMode,
    pub timeout_secs: u64,
    /// Persisted login cookies as `(name, value)` pairs.
    pub session_cookies: Vec<(String, String)>,
    /// Raw Set-Cookie headers from the successful login.
    pub session_cookie_headers: Vec<String>,
    /// Mirror that produced the login session.
    pub session_mirror: Option<String>,
}

impl Default for JmClientConfig {
    fn default() -> Self {
        Self {
            mirrors: DEFAULT_MIRRORS.iter().map(ToString::to_string).collect(),
            proxy: ProxyMode::System,
            timeout_secs: REQUEST_TIMEOUT_SECS,
            session_cookies: Vec::new(),
            session_cookie_headers: Vec::new(),
            session_mirror: None,
        }
    }
}

/// Result of a successful login, including cookies for persistence.
#[derive(Debug, Clone)]
pub struct LoginSession {
    pub profile: UserProfile,
    pub cookies: Vec<(String, String)>,
    pub cookie_headers: Vec<String>,
    pub mirror: String,
}

/// Errors surfaced by the API adapter.
#[derive(Debug, thiserror::Error)]
pub enum JmError {
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("runtime error: {0}")]
    Runtime(String),
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("api error {code}: {message}")]
    Api { code: i64, message: String },
    #[error("JM id redirect could not be resolved (aid={aid})")]
    Redirect { aid: i64 },
    #[error("image error: {0}")]
    Image(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("page load cancelled")]
    Cancelled,
    #[error("all mirrors failed; last error: {0}")]
    AllMirrorsFailed(Box<JmError>),
}

/// Decoded, un-scrambled page ready for the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageImage {
    pub bytes: Vec<u8>,
    pub mime: String,
}

/// One folder in the account favorites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteFolder {
    pub id: i64,
    pub name: String,
    pub count: u32,
}

/// One page of account favorites.
#[derive(Debug, Clone)]
pub struct FavoritePage {
    pub total: i64,
    pub count: i64,
    pub comics: Vec<SearchComic>,
    pub folders: Vec<FavoriteFolder>,
}

/// One weekly category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeeklyCategory {
    pub id: String,
    pub title: String,
    pub time: String,
}

/// Weekly content type filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeeklyType {
    pub id: String,
    pub title: String,
}

/// Weekly info from `/week`.
#[derive(Debug, Clone)]
pub struct WeeklyInfo {
    pub categories: Vec<WeeklyCategory>,
    pub types: Vec<WeeklyType>,
}

/// Weekly list from `/week/filter`.
#[derive(Debug, Clone)]
pub struct WeeklyPage {
    pub total: i64,
    pub comics: Vec<SearchComic>,
}

/// One page of the day/week/month ranking feed.
#[derive(Debug, Clone)]
pub struct RankingPage {
    pub total: i64,
    pub comics: Vec<SearchComic>,
}

/// One page of the weekday serialization feed.
#[derive(Debug, Clone)]
pub struct SerializationPage {
    pub total: i64,
    pub comics: Vec<SearchComic>,
}

/// One home recommendation shelf from `/promote`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromoteSection {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub comics: Vec<SearchComic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotePage {
    pub total: i64,
    pub comics: Vec<SearchComic>,
}

#[derive(Debug, Deserialize)]
struct JmResp {
    code: i64,
    data: serde_json::Value,
    #[serde(default, rename = "errorMsg")]
    error_msg: String,
}

#[derive(Debug, Deserialize)]
struct RedirectRespData {
    #[serde(rename = "redirect_aid")]
    redirect_aid: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchRespData {
    #[serde(rename = "search_query")]
    search_query: String,
    #[serde(deserialize_with = "string_or_i64")]
    total: i64,
    content: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchItem {
    id: String,
    name: String,
    author: String,
    category: Category,
    #[serde(rename = "category_sub")]
    category_sub: Category,
}

#[derive(Debug, Deserialize)]
struct Category {
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComicRespData {
    id: i64,
    name: String,
    author: Vec<String>,
    tags: Vec<String>,
    description: String,
    series: Vec<SeriesItem>,
    #[serde(default, rename = "related_list")]
    related_list: Vec<RelatedItem>,
    #[serde(default, rename = "is_favorite")]
    is_favorite: bool,
}

#[derive(Debug, Deserialize)]
struct RelatedItem {
    id: String,
    name: String,
    #[serde(default)]
    author: String,
}

#[derive(Debug, Deserialize)]
struct SeriesItem {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChapterRespData {
    id: i64,
    name: String,
    images: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct UserProfileResp {
    uid: String,
    username: String,
    photo: String,
}

#[derive(Debug, Deserialize)]
struct FavoriteRespData {
    #[serde(default)]
    list: Vec<SearchItem>,
    #[serde(default)]
    folder_list: Vec<serde_json::Value>,
    #[serde(default, deserialize_with = "string_or_i64")]
    total: i64,
    #[serde(default, deserialize_with = "string_or_i64")]
    count: i64,
}

#[derive(Debug, Deserialize)]
struct WeeklyInfoResp {
    #[serde(default)]
    categories: Vec<WeeklyCategoryResp>,
    #[serde(default, rename = "type")]
    types: Vec<WeeklyTypeResp>,
}

#[derive(Debug, Deserialize)]
struct WeeklyCategoryResp {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    time: String,
}

#[derive(Debug, Deserialize)]
struct WeeklyTypeResp {
    id: String,
    #[serde(default)]
    title: String,
}

#[derive(Debug, Deserialize)]
struct WeeklyListResp {
    #[serde(default, deserialize_with = "string_or_i64")]
    total: i64,
    #[serde(default)]
    list: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
struct PromoteSectionResp {
    #[serde(deserialize_with = "string_or_i64")]
    id: i64,
    #[serde(default)]
    title: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    content: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct RankingResp {
    #[serde(default, deserialize_with = "string_or_i64")]
    total: i64,
    #[serde(default)]
    content: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
struct SerializationResp {
    #[serde(default, deserialize_with = "string_or_i64")]
    total: i64,
    #[serde(default)]
    list: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
struct PromoteListResp {
    #[serde(default, deserialize_with = "string_or_i64")]
    total: i64,
    #[serde(default)]
    list: Vec<SearchItem>,
}

fn string_or_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    use serde_json::Value;

    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Number(number) => number
            .as_i64()
            .ok_or_else(|| D::Error::custom("number is not an i64")),
        Value::String(text) => text
            .parse()
            .map_err(|_| D::Error::custom("string is not an i64")),
        other => Err(D::Error::custom(format!(
            "expected number or string, got {other:?}"
        ))),
    }
}

fn now_unix() -> Result<u64, JmError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|err| JmError::Runtime(format!("system clock error: {err}")))
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

/// Cookie store that also records the pairs used by a login session.
struct RecordingJar {
    jar: reqwest::cookie::Jar,
    pairs: Mutex<Vec<(String, String)>>,
    raw: Mutex<Vec<String>>,
}

impl RecordingJar {
    fn new(cookies: &[(String, String)], raw: &[String]) -> Self {
        Self {
            jar: reqwest::cookie::Jar::default(),
            pairs: Mutex::new(cookies.to_vec()),
            raw: Mutex::new(raw.to_vec()),
        }
    }

    fn add_cookie_str(&self, cookie: &str, url: &str) {
        if let Ok(url) = Url::parse(url) {
            self.jar.add_cookie_str(cookie, &url);
        }
        if let Some((name, value)) = cookie.split_once('=') {
            let value = value.split(';').next().unwrap_or_default().trim();
            self.remember(name.trim(), value);
        }
    }

    fn remember(&self, name: &str, value: &str) {
        if name.is_empty() || value.is_empty() {
            return;
        }
        if let Ok(mut pairs) = self.pairs.lock() {
            pairs.retain(|(existing, _)| existing != name);
            pairs.push((name.to_owned(), value.to_owned()));
        }
    }

    fn pairs(&self) -> Vec<(String, String)> {
        self.pairs
            .lock()
            .map(|pairs| pairs.clone())
            .unwrap_or_default()
    }

    fn raw(&self) -> Vec<String> {
        self.raw.lock().map(|raw| raw.clone()).unwrap_or_default()
    }

    fn clear_raw(&self) {
        if let Ok(mut raw) = self.raw.lock() {
            raw.clear();
        }
    }
}

impl CookieStore for RecordingJar {
    fn set_cookies(&self, cookie_headers: &mut dyn Iterator<Item = &HeaderValue>, url: &Url) {
        let values: Vec<HeaderValue> = cookie_headers.cloned().collect();
        for value in &values {
            if let Ok(text) = value.to_str() {
                if let Ok(mut raw) = self.raw.lock()
                    && !raw.iter().any(|existing| existing == text)
                {
                    raw.push(text.to_owned());
                }
                if let Some((name, rest)) = text.split_once('=') {
                    let cookie_value = rest.split(';').next().unwrap_or_default().trim();
                    self.remember(name.trim(), cookie_value);
                }
            }
        }
        self.jar.set_cookies(&mut values.iter(), url);
    }

    fn cookies(&self, url: &Url) -> Option<HeaderValue> {
        self.jar.cookies(url)
    }
}

/// Blocking-friendly API client backed by a Tokio runtime.
pub struct JmClient {
    client: reqwest::Client,
    runtime: tokio::runtime::Runtime,
    mirrors: Vec<String>,
    active_mirror: Mutex<Option<String>>,
    scramble_cache: Mutex<HashMap<i64, i64>>,
    cookie_store: Arc<RecordingJar>,
}

impl JmClient {
    pub fn new() -> Result<Self, JmError> {
        Self::new_with_config(JmClientConfig::default())
    }

    pub fn new_with_config(config: JmClientConfig) -> Result<Self, JmError> {
        let cookie_store = Arc::new(RecordingJar::new(
            &config.session_cookies,
            &config.session_cookie_headers,
        ));
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .user_agent(USER_AGENT)
            .cookie_provider(cookie_store.clone());

        builder = match config.proxy {
            ProxyMode::System => builder,
            ProxyMode::Direct => builder.no_proxy(),
            ProxyMode::Custom(url) if !url.trim().is_empty() => {
                let proxy = reqwest::Proxy::all(url.trim())?;
                builder.proxy(proxy)
            }
            ProxyMode::Custom(_) => builder.no_proxy(),
        };

        let client = builder.build()?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|err| JmError::Runtime(err.to_string()))?;

        let mut mirrors = if config.mirrors.is_empty() {
            DEFAULT_MIRRORS.iter().map(ToString::to_string).collect()
        } else {
            config.mirrors
        };
        if let Some(mirror) = config.session_mirror.as_ref() {
            mirrors.retain(|item| item != mirror);
            mirrors.insert(0, mirror.clone());
        }

        for mirror in &mirrors {
            let url = format!("https://{mirror}/");
            if !config.session_cookie_headers.is_empty() && config.session_mirror.is_some() {
                if config.session_mirror.as_deref() != Some(mirror.as_str()) {
                    continue;
                }
                for cookie in &config.session_cookie_headers {
                    cookie_store.add_cookie_str(cookie, &url);
                }
                continue;
            }
            for (name, value) in &config.session_cookies {
                cookie_store.add_cookie_str(&format!("{name}={value}; Path=/"), &url);
            }
        }

        Ok(Self {
            client,
            runtime,
            mirrors,
            active_mirror: Mutex::new(None),
            scramble_cache: Mutex::new(HashMap::new()),
            cookie_store,
        })
    }

    /// Search comics. Tries the last working mirror first, then falls back.
    pub fn search(
        &self,
        keyword: &str,
        page: u32,
        sort: SearchSort,
    ) -> Result<SearchPage, JmError> {
        self.runtime
            .block_on(self.search_async(keyword, page, sort))
    }

    /// Fetch full comic detail.
    pub fn get_comic(&self, id: i64) -> Result<ComicDetail, JmError> {
        self.runtime.block_on(self.get_comic_async(id))
    }

    /// Related albums, falling back to a same-author search when the album
    /// response has no related list.
    pub fn related_comics(&self, id: i64) -> Result<Vec<SearchComic>, JmError> {
        let detail = self.get_comic(id)?;
        if !detail.related.is_empty() {
            return Ok(detail.related);
        }
        let Some(author) = detail.author.first().filter(|author| !author.is_empty()) else {
            return Ok(Vec::new());
        };
        let page = self.search(author, 1, SearchSort::Views)?;
        let mut comics: Vec<_> = page
            .comics
            .into_iter()
            .filter(|comic| comic.id != detail.id)
            .collect();
        comics.truncate(12);
        Ok(comics)
    }

    async fn search_async(
        &self,
        keyword: &str,
        page: u32,
        sort: SearchSort,
    ) -> Result<SearchPage, JmError> {
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.search_on(&mirror, keyword, page, sort).await {
                Ok(result) => {
                    self.remember_mirror(&mirror);
                    return Ok(result);
                }
                Err(JmError::Redirect { aid }) => match self.get_comic_on(&mirror, aid).await {
                    Ok(comic) => {
                        self.remember_mirror(&mirror);
                        return Ok(SearchPage {
                            keyword: keyword.to_owned(),
                            total: 1,
                            comics: vec![search_comic_from_detail(&comic)],
                        });
                    }
                    Err(err) => {
                        tracing::warn!(%mirror, error = %err, "redirect resolution failed");
                        last_error = Some(err);
                    }
                },
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "search mirror failed");
                    last_error = Some(err);
                }
            }
        }

        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn get_comic_async(&self, id: i64) -> Result<ComicDetail, JmError> {
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_comic_on(&mirror, id).await {
                Ok(comic) => {
                    self.remember_mirror(&mirror);
                    return Ok(comic);
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "get_comic mirror failed");
                    last_error = Some(err);
                }
            }
        }

        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    /// Log in and keep the session cookie in this client.
    pub fn login(&self, username: &str, password: &str) -> Result<UserProfile, JmError> {
        Ok(self.login_session(username, password)?.profile)
    }

    /// Log in and also return cookies so the host can persist the session.
    pub fn login_session(&self, username: &str, password: &str) -> Result<LoginSession, JmError> {
        self.runtime.block_on(self.login_async(username, password))
    }

    async fn login_async(&self, username: &str, password: &str) -> Result<LoginSession, JmError> {
        let mut last_error = None;
        for mirror in self.candidates() {
            self.cookie_store.clear_raw();
            match self.login_on(&mirror, username, password).await {
                Ok(profile) => {
                    self.remember_mirror(&mirror);
                    return Ok(LoginSession {
                        profile,
                        cookies: self.cookie_store.pairs(),
                        cookie_headers: self.cookie_store.raw(),
                        mirror,
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "login mirror failed");
                    last_error = Some(err);
                }
            }
        }

        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn login_on(
        &self,
        mirror: &str,
        username: &str,
        password: &str,
    ) -> Result<UserProfile, JmError> {
        let ts = now_unix()?;
        let token = sign(ts, APP_TOKEN_SECRET);
        let url = format!("https://{mirror}/login");
        let form = [("username", username), ("password", password)];

        let response = self
            .client
            .post(&url)
            .form(&form)
            .header("token", token)
            .header("tokenparam", format!("{ts},{APP_VERSION}"))
            .header("user-agent", USER_AGENT)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(JmError::Api {
                code: status.as_u16() as i64,
                message: truncate(&body, 200),
            });
        }

        let jm_resp: JmResp = serde_json::from_str(&body).map_err(|err| {
            JmError::InvalidResponse(format!(
                "login body is not a JmResp: {err}; body={}",
                truncate(&body, 200)
            ))
        })?;
        if jm_resp.code != 200 {
            return Err(JmError::Api {
                code: jm_resp.code,
                message: jm_resp.error_msg,
            });
        }

        let data = jm_resp
            .data
            .as_str()
            .ok_or_else(|| JmError::InvalidResponse("login data is not a string".to_owned()))?;
        let decrypted = decrypt_data(ts, data, APP_DATA_SECRET)?;
        let profile: UserProfileResp = serde_json::from_str(&decrypted).map_err(|err| {
            JmError::InvalidResponse(format!(
                "decrypted login data is not UserProfileResp: {err}; data={}",
                truncate(&decrypted, 200)
            ))
        })?;

        Ok(UserProfile {
            uid: profile.uid,
            username: profile.username,
            photo_url: format!("https://cdn-msp3.18comic.vip/media/users/{}", profile.photo),
        })
    }

    /// Fetch chapter metadata and ordered image file names.
    pub fn get_chapter(&self, id: i64) -> Result<ChapterDetail, JmError> {
        self.runtime.block_on(self.get_chapter_async(id))
    }

    /// Fetch the logged-in account's favorites.
    pub fn favorite_page(
        &self,
        page: u32,
        sort: &str,
        folder_id: i64,
    ) -> Result<FavoritePage, JmError> {
        self.runtime
            .block_on(self.favorite_page_async(page, sort, folder_id))
    }

    /// Add or remove a comic from the account favorites.
    pub fn toggle_favorite(&self, comic_id: i64) -> Result<(), JmError> {
        self.runtime.block_on(self.toggle_favorite_async(comic_id))
    }

    /// Fetch weekly info (categories and types), public.
    pub fn weekly_info(&self) -> Result<WeeklyInfo, JmError> {
        self.runtime.block_on(self.weekly_info_async())
    }

    /// Fetch a weekly list, public.
    pub fn weekly_list(&self, category_id: &str, kind: &str) -> Result<WeeklyPage, JmError> {
        self.runtime
            .block_on(self.weekly_list_async(category_id, kind))
    }

    /// Home recommendation shelves, public.
    pub fn promote_home(&self) -> Result<Vec<PromoteSection>, JmError> {
        self.runtime.block_on(self.promote_home_async())
    }

    /// Latest albums, public.
    pub fn latest_comics(&self, page: u32) -> Result<Vec<SearchComic>, JmError> {
        self.runtime.block_on(self.latest_comics_async(page))
    }

    /// Day/week/month ranking. `period` is `day`, `week` or `month`.
    pub fn ranking_comics(&self, period: &str, page: u32) -> Result<RankingPage, JmError> {
        self.runtime.block_on(self.ranking_async(period, page))
    }

    /// Weekday serialization feed. `date` is 0 (all) or 1..=7 (Mon..Sun).
    pub fn serialization_comics(&self, date: u32, page: u32) -> Result<SerializationPage, JmError> {
        self.runtime.block_on(self.serialization_async(date, page))
    }

    /// More albums from one home promote shelf.
    pub fn promote_list(&self, section_id: &str, page: u32) -> Result<PromotePage, JmError> {
        self.runtime
            .block_on(self.promote_list_async(section_id, page))
    }

    async fn promote_home_async(&self) -> Result<Vec<PromoteSection>, JmError> {
        let query = [("_", now_unix()?.to_string())];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/promote", &query).await {
                Ok(text) => {
                    let data: Vec<PromoteSectionResp> =
                        serde_json::from_str(&text).map_err(|err| {
                            JmError::InvalidResponse(format!(
                                "promote data is invalid: {err}; data={}",
                                truncate(&text, 200)
                            ))
                        })?;
                    self.remember_mirror(&mirror);
                    return Ok(data
                        .into_iter()
                        .map(|section| PromoteSection {
                            id: section.id.to_string(),
                            title: section.title,
                            kind: section.kind,
                            comics: section
                                .content
                                .into_iter()
                                .filter_map(|value| {
                                    serde_json::from_value::<SearchItem>(value)
                                        .ok()
                                        .and_then(search_comic_from_item)
                                })
                                .collect(),
                        })
                        .filter(|section| !section.comics.is_empty())
                        .collect());
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "promote mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn latest_comics_async(&self, page: u32) -> Result<Vec<SearchComic>, JmError> {
        let query = [("page", page.to_string())];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/latest", &query).await {
                Ok(text) => {
                    let items: Vec<SearchItem> = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "latest data is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(items
                        .into_iter()
                        .filter_map(search_comic_from_item)
                        .collect());
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "latest mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn ranking_async(&self, period: &str, page: u32) -> Result<RankingPage, JmError> {
        let order = match period {
            "day" => "mv_t",
            "week" => "mv_w",
            "month" => "mv_m",
            other => {
                return Err(JmError::InvalidResponse(format!(
                    "unknown ranking period: {other}"
                )));
            }
        };
        let query = [
            ("page", page.max(1).to_string()),
            ("order", String::new()),
            ("c", "0".to_owned()),
            ("o", order.to_owned()),
        ];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self
                .get_decrypted(&mirror, "/categories/filter", &query)
                .await
            {
                Ok(text) => {
                    let data: RankingResp = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "ranking data is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(RankingPage {
                        total: data.total,
                        comics: data
                            .content
                            .into_iter()
                            .filter_map(search_comic_from_item)
                            .collect(),
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "ranking mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn serialization_async(
        &self,
        date: u32,
        page: u32,
    ) -> Result<SerializationPage, JmError> {
        let query = [
            ("page", page.max(1).to_string()),
            ("date", date.min(7).to_string()),
        ];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/serialization", &query).await {
                Ok(text) => {
                    let data: SerializationResp = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "serialization data is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(SerializationPage {
                        total: data.total,
                        comics: data
                            .list
                            .into_iter()
                            .filter_map(search_comic_from_item)
                            .collect(),
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "serialization mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn promote_list_async(
        &self,
        section_id: &str,
        page: u32,
    ) -> Result<PromotePage, JmError> {
        let query = [
            ("id", section_id.to_owned()),
            ("page", page.saturating_sub(1).to_string()),
        ];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/promote_list", &query).await {
                Ok(text) => {
                    let data: PromoteListResp = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "promote list is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(PromotePage {
                        total: data.total,
                        comics: data
                            .list
                            .into_iter()
                            .filter_map(search_comic_from_item)
                            .collect(),
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "promote list mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn favorite_page_async(
        &self,
        page: u32,
        sort: &str,
        folder_id: i64,
    ) -> Result<FavoritePage, JmError> {
        let query = [
            ("page", page.to_string()),
            ("o", sort.to_owned()),
            ("folder_id", folder_id.to_string()),
        ];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/favorite", &query).await {
                Ok(text) => {
                    let data: FavoriteRespData = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "favorite data is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(FavoritePage {
                        total: data.total,
                        count: data.count,
                        comics: data
                            .list
                            .into_iter()
                            .filter_map(search_comic_from_item)
                            .collect(),
                        folders: data
                            .folder_list
                            .iter()
                            .filter_map(favorite_folder_from_value)
                            .collect(),
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "favorite mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn toggle_favorite_async(&self, comic_id: i64) -> Result<(), JmError> {
        let form = [("aid", comic_id.to_string())];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.post_decrypted(&mirror, "/favorite", &form).await {
                Ok(_) => {
                    self.remember_mirror(&mirror);
                    return Ok(());
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "toggle favorite failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn weekly_info_async(&self) -> Result<WeeklyInfo, JmError> {
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/week", &[]).await {
                Ok(text) => {
                    let data: WeeklyInfoResp = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "weekly info is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(WeeklyInfo {
                        categories: data
                            .categories
                            .into_iter()
                            .map(|item| WeeklyCategory {
                                id: item.id,
                                title: item.title,
                                time: item.time,
                            })
                            .collect(),
                        types: data
                            .types
                            .into_iter()
                            .map(|item| WeeklyType {
                                id: item.id,
                                title: item.title,
                            })
                            .collect(),
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "weekly info mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn weekly_list_async(
        &self,
        category_id: &str,
        kind: &str,
    ) -> Result<WeeklyPage, JmError> {
        let query = [("id", category_id.to_owned()), ("type", kind.to_owned())];
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_decrypted(&mirror, "/week/filter", &query).await {
                Ok(text) => {
                    let data: WeeklyListResp = serde_json::from_str(&text).map_err(|err| {
                        JmError::InvalidResponse(format!(
                            "weekly list is invalid: {err}; data={}",
                            truncate(&text, 200)
                        ))
                    })?;
                    self.remember_mirror(&mirror);
                    return Ok(WeeklyPage {
                        total: data.total,
                        comics: data
                            .list
                            .into_iter()
                            .filter_map(search_comic_from_item)
                            .collect(),
                    });
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "weekly list mirror failed");
                    last_error = Some(err);
                }
            }
        }
        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    /// Download cover bytes for offline display.
    pub fn fetch_cover(&self, url: &str) -> Result<Vec<u8>, JmError> {
        self.runtime.block_on(self.fetch_image_bytes(url))
    }

    /// Fetch, decode and un-scramble one chapter page.
    pub fn get_page(&self, chapter_id: i64, filename: &str) -> Result<PageImage, JmError> {
        let scramble_id = self.scramble_id(chapter_id)?;
        self.runtime
            .block_on(self.fetch_page(chapter_id, filename, scramble_id))
    }

    /// Fetch one page, aborting when the token is cancelled.
    pub fn get_page_cancellable(
        &self,
        chapter_id: i64,
        filename: &str,
        token: tokio_util::sync::CancellationToken,
    ) -> Result<PageImage, JmError> {
        if token.is_cancelled() {
            return Err(JmError::Cancelled);
        }
        let scramble_id = self.scramble_id(chapter_id)?;
        if token.is_cancelled() {
            return Err(JmError::Cancelled);
        }

        self.runtime.block_on(async {
            tokio::select! {
                result = self.fetch_page(chapter_id, filename, scramble_id) => result,
                () = token.cancelled() => Err(JmError::Cancelled),
            }
        })
    }

    fn scramble_id(&self, chapter_id: i64) -> Result<i64, JmError> {
        if let Ok(cache) = self.scramble_cache.lock()
            && let Some(value) = cache.get(&chapter_id)
        {
            return Ok(*value);
        }

        let value = self
            .runtime
            .block_on(self.get_scramble_id_async(chapter_id))?;
        if let Ok(mut cache) = self.scramble_cache.lock() {
            cache.insert(chapter_id, value);
        }
        Ok(value)
    }

    async fn get_chapter_async(&self, id: i64) -> Result<ChapterDetail, JmError> {
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.get_chapter_on(&mirror, id).await {
                Ok(chapter) => {
                    self.remember_mirror(&mirror);
                    return Ok(chapter);
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "get_chapter mirror failed");
                    last_error = Some(err);
                }
            }
        }

        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn get_chapter_on(&self, mirror: &str, id: i64) -> Result<ChapterDetail, JmError> {
        let query = [("id", id.to_string())];
        let decrypted = self.get_decrypted(mirror, "/chapter", &query).await?;
        let chapter: ChapterRespData = serde_json::from_str(&decrypted).map_err(|err| {
            JmError::InvalidResponse(format!(
                "decrypted data is not ChapterRespData: {err}; data={}",
                truncate(&decrypted, 200)
            ))
        })?;

        Ok(ChapterDetail {
            id: ChapterId::new(chapter.id),
            title: if chapter.name.is_empty() {
                "第1话".to_owned()
            } else {
                chapter.name
            },
            images: chapter.images,
        })
    }

    async fn get_scramble_id_async(&self, chapter_id: i64) -> Result<i64, JmError> {
        let ts = now_unix()?;
        let mut last_error = None;
        for mirror in self.candidates() {
            let query = [
                ("id", chapter_id.to_string()),
                ("v", ts.to_string()),
                ("mode", "vertical".to_owned()),
                ("page", "0".to_owned()),
                ("app_img_shunt", "1".to_owned()),
                ("express", "off".to_owned()),
            ];
            match self
                .get_raw_text(&mirror, "/chapter_view_template", &query)
                .await
            {
                Ok(body) => {
                    self.remember_mirror(&mirror);
                    let value = body
                        .split("var scramble_id = ")
                        .nth(1)
                        .and_then(|value| value.split(';').next())
                        .and_then(|value| value.trim().parse::<i64>().ok())
                        .unwrap_or(220_980);
                    return Ok(value);
                }
                Err(err) => {
                    tracing::warn!(%mirror, error = %err, "scramble_id mirror failed");
                    last_error = Some(err);
                }
            }
        }

        Err(last_error.map_or_else(
            || JmError::InvalidResponse("no mirrors configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn fetch_page(
        &self,
        chapter_id: i64,
        filename: &str,
        scramble_id: i64,
    ) -> Result<PageImage, JmError> {
        let mut last_error = None;
        for host in IMAGE_HOSTS {
            let url = format!("https://{host}/media/photos/{chapter_id}/{filename}");
            match self.fetch_image_bytes(&url).await {
                Ok(bytes) => {
                    if filename.to_ascii_lowercase().ends_with(".gif") {
                        return Ok(PageImage {
                            bytes,
                            mime: "image/gif".to_owned(),
                        });
                    }
                    return unscramble_page(bytes, chapter_id, filename, scramble_id);
                }
                Err(err) => {
                    tracing::warn!(%url, error = %err, "image host failed");
                    last_error = Some(err);
                }
            }
        }

        Err(last_error.map_or_else(
            || JmError::Image("no image host configured".to_owned()),
            |err| JmError::AllMirrorsFailed(Box::new(err)),
        ))
    }

    async fn fetch_image_bytes(&self, url: &str) -> Result<Vec<u8>, JmError> {
        let response = self.client.get(url).send().await?;
        if !response.status().is_success() {
            return Err(JmError::Image(format!(
                "HTTP {} for {url}",
                response.status()
            )));
        }
        let mut bytes = response.bytes().await?.to_vec();
        if bytes.is_empty() {
            // The CDN sometimes caches an empty response; retry with a
            // timestamp query to bypass it.
            let ts = now_unix()?;
            let response = self
                .client
                .get(url)
                .query(&[("ts", ts.to_string())])
                .send()
                .await?;
            if !response.status().is_success() {
                return Err(JmError::Image(format!(
                    "HTTP {} for {url} (retry)",
                    response.status()
                )));
            }
            bytes = response.bytes().await?.to_vec();
        }
        Ok(bytes)
    }

    async fn get_raw_text(
        &self,
        mirror: &str,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<String, JmError> {
        let ts = now_unix()?;
        let token = sign(ts, APP_TOKEN_SECRET);
        let url = format!("https://{mirror}{path}");
        let response = self
            .client
            .get(&url)
            .query(query)
            .header("token", token)
            .header("tokenparam", format!("{ts},{APP_VERSION}"))
            .header("user-agent", USER_AGENT)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(JmError::InvalidResponse(format!(
                "HTTP {status}: {}",
                truncate(&body, 200)
            )));
        }
        Ok(body)
    }

    fn candidates(&self) -> Vec<String> {
        let mut candidates = Vec::with_capacity(self.mirrors.len());
        if let Some(active) = self.active_mirror.lock().ok().and_then(|m| m.clone()) {
            candidates.push(active);
        }
        for mirror in &self.mirrors {
            if !candidates.contains(mirror) {
                candidates.push(mirror.clone());
            }
        }
        candidates
    }

    fn remember_mirror(&self, mirror: &str) {
        if let Ok(mut active) = self.active_mirror.lock() {
            *active = Some(mirror.to_owned());
        }
    }

    async fn search_on(
        &self,
        mirror: &str,
        keyword: &str,
        page: u32,
        sort: SearchSort,
    ) -> Result<SearchPage, JmError> {
        let query = [
            ("main_tag", "0".to_owned()),
            ("search_query", keyword.to_owned()),
            ("page", page.to_string()),
            ("o", sort.as_str().to_owned()),
        ];
        let decrypted = self.get_decrypted(mirror, "/search", &query).await?;

        if let Ok(redirect) = serde_json::from_str::<RedirectRespData>(&decrypted) {
            return Err(JmError::Redirect {
                aid: redirect.redirect_aid,
            });
        }

        let page_data: SearchRespData = serde_json::from_str(&decrypted).map_err(|err| {
            JmError::InvalidResponse(format!(
                "decrypted data is not SearchRespData: {err}; data={}",
                truncate(&decrypted, 200)
            ))
        })?;

        let comics = page_data
            .content
            .into_iter()
            .filter_map(|item| {
                let id = item.id.parse::<i64>().ok()?;
                Some(SearchComic {
                    id: ComicId::new(id),
                    name: item.name,
                    author: item.author,
                    category: item.category.title.unwrap_or_default(),
                    category_sub: item.category_sub.title.unwrap_or_default(),
                    cover_url: cover_url(id),
                })
            })
            .collect();

        Ok(SearchPage {
            keyword: page_data.search_query,
            total: page_data.total,
            comics,
        })
    }

    async fn get_comic_on(&self, mirror: &str, id: i64) -> Result<ComicDetail, JmError> {
        let query = [("id", id.to_string())];
        let decrypted = self.get_decrypted(mirror, "/album", &query).await?;
        let comic: ComicRespData = serde_json::from_str(&decrypted).map_err(|err| {
            JmError::InvalidResponse(format!(
                "decrypted data is not ComicRespData: {err}; data={}",
                truncate(&decrypted, 200)
            ))
        })?;

        let chapters: Vec<ChapterSummary> = comic
            .series
            .into_iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let chapter_id = item.id.parse::<i64>().ok()?;
                #[allow(clippy::cast_possible_wrap)]
                let order = (index + 1) as i64;
                let title = if item.name.is_empty() {
                    format!("第{order}话")
                } else {
                    format!("第{order}话 {}", item.name)
                };
                Some(ChapterSummary {
                    id: ChapterId::new(chapter_id),
                    title,
                    order,
                })
            })
            .collect();

        let chapters = if chapters.is_empty() {
            // Some one-shot works expose no series; the chapter id equals the
            // comic id in that case (same product rule as the original app).
            vec![ChapterSummary {
                id: ChapterId::new(comic.id),
                title: "第1话".to_owned(),
                order: 1,
            }]
        } else {
            chapters
        };

        let related = comic
            .related_list
            .into_iter()
            .filter_map(related_comic_from_item)
            .collect();

        Ok(ComicDetail {
            id: ComicId::new(comic.id),
            name: comic.name,
            author: comic.author,
            tags: comic.tags,
            description: comic.description,
            cover_url: cover_url(comic.id),
            chapters,
            related,
            is_favorite: comic.is_favorite,
        })
    }

    async fn get_decrypted(
        &self,
        mirror: &str,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<String, JmError> {
        let ts = now_unix()?;
        let token = sign(ts, APP_TOKEN_SECRET);
        let url = format!("https://{mirror}{path}");

        let response = self
            .client
            .get(&url)
            .query(query)
            .header("token", token)
            .header("tokenparam", format!("{ts},{APP_VERSION}"))
            .header("user-agent", USER_AGENT)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                return Err(JmError::Api {
                    code: 401,
                    message: "login required".to_owned(),
                });
            }
            return Err(JmError::InvalidResponse(format!(
                "HTTP {status}: {}",
                truncate(&body, 200)
            )));
        }

        let jm_resp: JmResp = serde_json::from_str(&body).map_err(|err| {
            JmError::InvalidResponse(format!(
                "body is not a JmResp: {err}; body={}",
                truncate(&body, 200)
            ))
        })?;
        if jm_resp.code != 200 {
            return Err(JmError::Api {
                code: jm_resp.code,
                message: jm_resp.error_msg,
            });
        }

        let data = jm_resp
            .data
            .as_str()
            .ok_or_else(|| JmError::InvalidResponse("data is not a string".to_owned()))?;
        decrypt_data(ts, data, APP_DATA_SECRET)
    }

    async fn post_decrypted(
        &self,
        mirror: &str,
        path: &str,
        form: &[(&str, String)],
    ) -> Result<String, JmError> {
        let ts = now_unix()?;
        let token = sign(ts, APP_TOKEN_SECRET);
        let url = format!("https://{mirror}{path}");

        let response = self
            .client
            .post(&url)
            .form(form)
            .header("token", token)
            .header("tokenparam", format!("{ts},{APP_VERSION}"))
            .header("user-agent", USER_AGENT)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                return Err(JmError::Api {
                    code: 401,
                    message: "login required".to_owned(),
                });
            }
            return Err(JmError::InvalidResponse(format!(
                "HTTP {status}: {}",
                truncate(&body, 200)
            )));
        }

        let jm_resp: JmResp = serde_json::from_str(&body).map_err(|err| {
            JmError::InvalidResponse(format!(
                "body is not a JmResp: {err}; body={}",
                truncate(&body, 200)
            ))
        })?;
        if jm_resp.code != 200 {
            return Err(JmError::Api {
                code: jm_resp.code,
                message: jm_resp.error_msg,
            });
        }

        let data = jm_resp
            .data
            .as_str()
            .ok_or_else(|| JmError::InvalidResponse("data is not a string".to_owned()))?;
        decrypt_data(ts, data, APP_DATA_SECRET)
    }
}

/// Block count used to reverse the vertical image scrambling.
#[must_use]
pub fn calculate_block_num(scramble_id: i64, chapter_id: i64, filename: &str) -> u32 {
    if chapter_id < scramble_id {
        0
    } else if chapter_id < 268_850 {
        10
    } else {
        let x = if chapter_id < 421_926 { 10 } else { 8 };
        let stem = Path::new(filename)
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or(filename);
        let hash = crate::crypto::md5_hex(&format!("{chapter_id}{stem}"));
        let mut block_num = hash.chars().last().unwrap_or('0') as u32;
        block_num %= x;
        block_num * 2 + 2
    }
}

fn unscramble_page(
    bytes: Vec<u8>,
    chapter_id: i64,
    filename: &str,
    scramble_id: i64,
) -> Result<PageImage, JmError> {
    let block_num = calculate_block_num(scramble_id, chapter_id, filename);
    let mut image =
        image::load_from_memory(&bytes).map_err(|err| JmError::Image(err.to_string()))?;

    if block_num > 1 {
        image = image::DynamicImage::ImageRgb8(stitch_image(&image.to_rgb8(), block_num));
    }

    let mut output = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut output), image::ImageFormat::Jpeg)
        .map_err(|err| JmError::Image(err.to_string()))?;

    Ok(PageImage {
        bytes: output,
        mime: "image/jpeg".to_owned(),
    })
}

fn stitch_image(source: &image::RgbImage, block_num: u32) -> image::RgbImage {
    let (width, height) = source.dimensions();
    let mut output = image::RgbImage::new(width, height);
    let remainder_height = height % block_num;

    for block in 0..block_num {
        let mut block_height = height / block_num;
        let source_y_start = height - (block_height * (block + 1)) - remainder_height;
        let mut target_y_start = block_height * block;
        if block == 0 {
            block_height += remainder_height;
        } else {
            target_y_start += remainder_height;
        }

        for y in 0..block_height {
            for x in 0..width {
                let pixel = source.get_pixel(x, source_y_start + y);
                output.put_pixel(x, target_y_start + y, *pixel);
            }
        }
    }

    output
}

fn cover_url(id: i64) -> String {
    format!("{IMAGE_BASE}/{id}_3x4.jpg")
}

fn favorite_folder_from_value(value: &serde_json::Value) -> Option<FavoriteFolder> {
    let id = value.get("id").and_then(|value| {
        value
            .as_i64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
    })?;
    let name = value
        .get("name")
        .or_else(|| value.get("title"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let count = value
        .get("count")
        .or_else(|| value.get("total"))
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        })
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    Some(FavoriteFolder { id, name, count })
}

fn search_comic_from_item(item: SearchItem) -> Option<SearchComic> {
    let id = item.id.parse::<i64>().ok()?;
    Some(SearchComic {
        id: ComicId::new(id),
        name: item.name,
        author: item.author,
        category: item.category.title.unwrap_or_default(),
        category_sub: item.category_sub.title.unwrap_or_default(),
        cover_url: cover_url(id),
    })
}

fn related_comic_from_item(item: RelatedItem) -> Option<SearchComic> {
    let id = item.id.parse::<i64>().ok()?;
    Some(SearchComic {
        id: ComicId::new(id),
        name: item.name,
        author: item.author,
        category: String::new(),
        category_sub: String::new(),
        cover_url: cover_url(id),
    })
}

fn search_comic_from_detail(comic: &ComicDetail) -> SearchComic {
    SearchComic {
        id: comic.id,
        name: comic.name.clone(),
        author: comic.author.join(", "),
        category: comic.tags.first().cloned().unwrap_or_default(),
        category_sub: String::new(),
        cover_url: comic.cover_url.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_is_char_safe() {
        assert_eq!(truncate("你好世界", 2), "你好");
    }

    #[test]
    fn block_num_branches() {
        assert_eq!(calculate_block_num(220_980, 100_000, "00001.webp"), 0);
        assert_eq!(calculate_block_num(220_980, 250_000, "00001.webp"), 10);
        let value = calculate_block_num(220_980, 430_000, "00001.webp");
        assert!((2..=16).contains(&value));
        assert_eq!(value % 2, 0);
    }

    #[test]
    fn stitch_reverses_vertical_blocks() {
        let mut source = image::RgbImage::new(1, 4);
        source.put_pixel(0, 0, image::Rgb([0, 0, 0]));
        source.put_pixel(0, 1, image::Rgb([1, 1, 1]));
        source.put_pixel(0, 2, image::Rgb([2, 2, 2]));
        source.put_pixel(0, 3, image::Rgb([3, 3, 3]));

        let output = stitch_image(&source, 2);
        let rows: Vec<u8> = (0..4).map(|y| output.get_pixel(0, y).0[0]).collect();
        assert_eq!(rows, vec![2, 3, 0, 1]);
    }

    #[test]
    fn cover_url_uses_album_thumbnail() {
        assert_eq!(
            cover_url(384524),
            "https://cdn-msp3.18comic.vip/media/albums/384524_3x4.jpg"
        );
    }

    #[test]
    fn promote_sections_accept_numeric_ids_and_parse_items() {
        let sections: Vec<PromoteSectionResp> = serde_json::from_str(
            r#"[{
                "id": 998,
                "title": "Shelf",
                "type": "not_in_category_id",
                "content": [{
                    "id": "1455591",
                    "name": "Album",
                    "author": "Author",
                    "category": {"id": "5", "title": "Korean"},
                    "category_sub": {"id": null, "title": null}
                }]
            }]"#,
        )
        .unwrap();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].id, 998);
        let comic: SearchItem = serde_json::from_value(sections[0].content[0].clone()).unwrap();
        let comic = search_comic_from_item(comic).unwrap();
        assert_eq!(comic.id.get(), 1455591);
        assert_eq!(comic.category, "Korean");
    }

    #[test]
    fn comic_resp_reads_snake_favorite_and_related_without_category() {
        let comic: ComicRespData = serde_json::from_str(
            r#"{
                "id": 384524,
                "name": "Look Back",
                "author": ["Tatsuki"],
                "tags": ["Drama"],
                "description": "",
                "series": [],
                "related_list": [
                    {"id": "149", "name": "Related", "author": "Someone", "image": ""}
                ],
                "is_favorite": true
            }"#,
        )
        .unwrap();

        assert!(comic.is_favorite);
        assert_eq!(comic.related_list.len(), 1);
        let related = related_comic_from_item(comic.related_list.into_iter().next().unwrap())
            .expect("related item should parse");
        assert_eq!(related.id.get(), 149);
        assert_eq!(related.author, "Someone");
        assert_eq!(related.cover_url, cover_url(149));
    }
}
