use serde::{Deserialize, Serialize};

/// Minimal logged-in user profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub uid: String,
    pub username: String,
    pub photo_url: String,
}
