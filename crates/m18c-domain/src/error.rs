use std::fmt;

use serde::{Deserialize, Serialize};

/// Stable error category, suitable for matching in UI, CLI and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Network,
    Protocol,
    Auth,
    NotFound,
    RateLimited,
    Storage,
    Export,
    Config,
    Reader,
    Internal,
}

impl ErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::Protocol => "protocol",
            Self::Auth => "auth",
            Self::NotFound => "not_found",
            Self::RateLimited => "rate_limited",
            Self::Storage => "storage",
            Self::Export => "export",
            Self::Config => "config",
            Self::Reader => "reader",
            Self::Internal => "internal",
        }
    }

    #[must_use]
    pub const fn retryable(self) -> bool {
        matches!(self, Self::Network | Self::RateLimited)
    }
}

/// Application-level error with a stable code and user-facing message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl AppError {
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }

    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    #[must_use]
    pub const fn retryable(&self) -> bool {
        self.code.retryable()
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_code_round_trip() {
        let err = AppError::new(ErrorCode::Network, "timeout");
        let json = serde_json::to_string(&err).unwrap();
        let decoded: AppError = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, err);
        assert!(decoded.retryable());
    }
}
