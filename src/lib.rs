//! SigmaOS-notify — desktop notification daemon, client spool, rules engine,
//! and history store.
//!
//! Inspired by `dunst`, `mako`, and the freedesktop Desktop Notifications spec.
//! Transport is a filesystem spool (`in/`/`done/`/`failed/`) until a D-Bus
//! binding lands; the model already carries spec fields (app_name, summary,
//! urgency, timeout, actions) so a D-Bus frontend can map 1:1.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod daemon;
pub mod history;
pub mod notification;
pub mod rules;
pub mod spool;

pub use daemon::{poll_once, Processed};
pub use history::{History, HistoryEntry};
pub use notification::{Notification, NotifyError, Urgency};
pub use rules::{apply as apply_rules, Rule, RuleOutcome, RuleSet};
pub use spool::Spool;
