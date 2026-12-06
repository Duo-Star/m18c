use serde::{Deserialize, Serialize};

use crate::ids::ChapterId;

/// Chapter metadata plus the ordered image file names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterDetail {
    pub id: ChapterId,
    pub title: String,
    pub images: Vec<String>,
}
