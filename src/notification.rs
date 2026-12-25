//! Notification model — freedesktop Notifications-spec-inspired fields.

use serde::{Deserialize, Serialize};

/// Urgency level (spec: low=0, normal=1, critical=2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Urgency {
    /// Low — passive information.
    Low,
    /// Normal — default.
    #[default]
    Normal,
    /// Critical — requires attention, usually ignores timeout.
    Critical,
}

impl Urgency {
    /// Parse from spec hint string.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "low" => Some(Urgency::Low),
            "normal" => Some(Urgency::Normal),
            "critical" => Some(Urgency::Critical),
            _ => None,
        }
    }
}

/// A desktop notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    /// Unique id assigned by the daemon/spool writer.
    #[serde(default)]
    pub id: u64,
    /// Sending application name (spec `app_name`).
    pub app_name: String,
    /// Short title (spec `summary`).
    pub summary: String,
    /// Optional body text.
    #[serde(default)]
    pub body: String,
    /// Urgency.
    #[serde(default)]
    pub urgency: Urgency,
    /// Display timeout in ms; 0 = server default, -1 = never expire.
    #[serde(default)]
    pub timeout_ms: i32,
    /// Optional icon name/path hint.
    #[serde(default)]
    pub icon: Option<String>,
    /// Optional category hint (e.g. `email`, `device`).
    #[serde(default)]
    pub category: Option<String>,
    /// Optional action buttons `(key, label)`.
    #[serde(default)]
    pub actions: Vec<(String, String)>,
}

impl Notification {
    /// Create a minimal notification.
    pub fn new(app_name: impl Into<String>, summary: impl Into<String>) -> Self {
        Self {
            id: 0,
            app_name: app_name.into(),
            summary: summary.into(),
            body: String::new(),
            urgency: Urgency::default(),
            timeout_ms: 0,
            icon: None,
            category: None,
            actions: Vec::new(),
        }
    }

    /// Validate required fields.
    pub fn validate(&self) -> Result<(), NotifyError> {
        if self.app_name.trim().is_empty() {
            return Err(NotifyError::Invalid("app_name must not be empty"));
        }
        if self.summary.trim().is_empty() {
            return Err(NotifyError::Invalid("summary must not be empty"));
        }
        if self.timeout_ms < -1 {
            return Err(NotifyError::Invalid("timeout_ms must be >= -1"));
        }
        Ok(())
    }
}

/// Notification errors.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NotifyError {
    /// Invalid notification content.
    #[error("invalid notification: {0}")]
    Invalid(&'static str),
    /// I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}
