//! jmcomic API client.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use m18c_domain::{
    ChapterId, ChapterSummary, ComicDetail, ComicId, SearchComic, SearchPage, SearchSort,
};
use serde::Deserialize;

use crate::crypto::{decrypt_data, sign};

const APP_TOKEN_SECRET: &str = "18comicAPP";
const APP_DATA_SECRET: &str = "185Hcomic3PAPP7R";
const APP_VERSION: &str = "2.0.13";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";
const IMAGE_BASE: &str = "https://cdn-msp3.18comic.vip/media/albums";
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
    #[error("all mirrors failed; last error: {0}")]
    AllMirrorsFailed(Box<JmError>),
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
}

impl JmClient {
    pub fn new() -> Result<Self, JmError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .user_agent(USER_AGENT)
            .build()?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|err| JmError::Runtime(err.to_string()))?;

        Ok(Self {
            client,
            runtime,
            mirrors: DEFAULT_MIRRORS.iter().map(ToString::to_string).collect(),
            active_mirror: Mutex::new(None),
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
    fn cover_url_uses_album_thumbnail() {
        assert_eq!(
            cover_url(384524),
            "https://cdn-msp3.18comic.vip/media/albums/384524_3x4.jpg"
        );
    }
}
