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
}

impl Default for JmClientConfig {
    fn default() -> Self {
        Self {
            mirrors: DEFAULT_MIRRORS.iter().map(ToString::to_string).collect(),
            proxy: ProxyMode::System,
            timeout_secs: REQUEST_TIMEOUT_SECS,
        }
    }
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

/// Blocking-friendly API client backed by a Tokio runtime.
pub struct JmClient {
    client: reqwest::Client,
    runtime: tokio::runtime::Runtime,
    mirrors: Vec<String>,
    active_mirror: Mutex<Option<String>>,
    scramble_cache: Mutex<HashMap<i64, i64>>,
}

impl JmClient {
    pub fn new() -> Result<Self, JmError> {
        Self::new_with_config(JmClientConfig::default())
    }

    pub fn new_with_config(config: JmClientConfig) -> Result<Self, JmError> {
        let cookie_jar = Arc::new(reqwest::cookie::Jar::default());
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .user_agent(USER_AGENT)
            .cookie_provider(cookie_jar.clone());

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

        let mirrors = if config.mirrors.is_empty() {
            DEFAULT_MIRRORS.iter().map(ToString::to_string).collect()
        } else {
            config.mirrors
        };

        Ok(Self {
            client,
            runtime,
            mirrors,
            active_mirror: Mutex::new(None),
            scramble_cache: Mutex::new(HashMap::new()),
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
        self.runtime.block_on(self.login_async(username, password))
    }

    async fn login_async(&self, username: &str, password: &str) -> Result<UserProfile, JmError> {
        let mut last_error = None;
        for mirror in self.candidates() {
            match self.login_on(&mirror, username, password).await {
                Ok(profile) => {
                    self.remember_mirror(&mirror);
                    return Ok(profile);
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

        Ok(ComicDetail {
            id: ComicId::new(comic.id),
            name: comic.name,
            author: comic.author,
            tags: comic.tags,
            description: comic.description,
            cover_url: cover_url(comic.id),
            chapters,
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
}
