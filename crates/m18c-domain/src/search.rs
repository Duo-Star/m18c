use serde::{Deserialize, Serialize};

use crate::ids::ComicId;

/// Sort order accepted by the search endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SearchSort {
    #[default]
    Latest,
    Views,
    Pictures,
    Likes,
}

impl SearchSort {
    /// API parameter for the `o` field.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Latest => "mr",
            Self::Views => "mv",
            Self::Pictures => "mp",
            Self::Likes => "tf",
        }
    }

    /// Parse a user-facing string such as `latest` / `views`.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "latest" | "new" | "mr" => Some(Self::Latest),
            "views" | "view" | "mv" => Some(Self::Views),
            "pictures" | "picture" | "mp" => Some(Self::Pictures),
            "likes" | "like" | "tf" => Some(Self::Likes),
            _ => None,
        }
    }
}

/// One comic in a search result list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchComic {
    pub id: ComicId,
    pub name: String,
    pub author: String,
    pub category: String,
    pub category_sub: String,
    pub cover_url: String,
}

/// A page of search results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchPage {
    pub keyword: String,
    pub total: i64,
    pub comics: Vec<SearchComic>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_maps_to_api_values() {
        assert_eq!(SearchSort::Latest.as_str(), "mr");
        assert_eq!(SearchSort::Views.as_str(), "mv");
        assert_eq!(SearchSort::Pictures.as_str(), "mp");
        assert_eq!(SearchSort::Likes.as_str(), "tf");
    }

    #[test]
    fn sort_parses_user_strings() {
        assert_eq!(SearchSort::parse("latest"), Some(SearchSort::Latest));
        assert_eq!(SearchSort::parse("VIEWS"), Some(SearchSort::Views));
        assert_eq!(SearchSort::parse("nope"), None);
    }
}
