use serde::{Deserialize, Serialize};

use crate::ids::{ChapterId, ComicId};
use crate::search::SearchComic;

/// A chapter summary used by the detail page and reader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterSummary {
    pub id: ChapterId,
    pub title: String,
    pub order: i64,
}

/// Full comic detail, including chapter list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComicDetail {
    pub id: ComicId,
    pub name: String,
    pub author: Vec<String>,
    pub tags: Vec<String>,
    pub description: String,
    pub cover_url: String,
    pub chapters: Vec<ChapterSummary>,
    #[serde(default)]
    pub related: Vec<SearchComic>,
    #[serde(default)]
    pub is_favorite: bool,
}
