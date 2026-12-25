//! Rule engine — dunst/mako-style per-notification overrides.
//!
//! Rules match on app name / summary substring (case-insensitive) / urgency /
//! category and can override timeout, force silent (history-only), or set a
//! `script` hook command run by the daemon.

use crate::notification::{Notification, Urgency};
use serde::{Deserialize, Serialize};

/// A single notification rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Optional app-name substring (case-insensitive).
    #[serde(default)]
    pub app: Option<String>,
    /// Optional summary substring (case-insensitive).
    #[serde(default)]
    pub match_summary: Option<String>,
    /// Optional exact urgency filter.
    #[serde(default)]
    pub urgency: Option<Urgency>,
    /// Optional category filter.
    #[serde(default)]
    pub category: Option<String>,
    /// Override display timeout (ms; -1 = sticky).
    #[serde(default)]
    pub timeout_ms: Option<i32>,
    /// If true, record to history but do not pop up.
    #[serde(default)]
    pub silent: bool,
    /// Optional command run by the daemon for this notification
    /// (argv; `{summary}`/`{app}`/`{body}` placeholders substituted).
    #[serde(default)]
    pub script: Option<Vec<String>>,
}

impl Rule {
    /// Whether this rule matches `n`.
    pub fn matches(&self, n: &Notification) -> bool {
        if let Some(app) = &self.app {
            if !n
                .app_name
                .to_ascii_lowercase()
                .contains(&app.to_ascii_lowercase())
            {
                return false;
            }
        }
        if let Some(ms) = &self.match_summary {
            if !n
                .summary
                .to_ascii_lowercase()
                .contains(&ms.to_ascii_lowercase())
            {
                return false;
            }
        }
        if let Some(u) = self.urgency {
            if n.urgency != u {
                return false;
            }
        }
        if let Some(cat) = &self.category {
            match &n.category {
                Some(c) if c.eq_ignore_ascii_case(cat) => {}
                _ => return false,
            }
        }
        true
    }
}

/// Ordered rule set; first match per field wins (later rules fill unset fields).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RuleSet {
    /// Rules in priority order.
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// Outcome of applying rules to a notification.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleOutcome {
    /// Effective timeout after rules.
    pub timeout_ms: i32,
    /// Whether popup is suppressed (history-only).
    pub silent: bool,
    /// Script argv to run, if any.
    pub script: Option<Vec<String>>,
    /// Ids of rules that contributed.
    pub matched: Vec<usize>,
}

/// Apply `rules` to `n`, returning the effective outcome.
pub fn apply(rules: &RuleSet, n: &Notification) -> RuleOutcome {
    let mut out = RuleOutcome {
        timeout_ms: n.timeout_ms,
        silent: false,
        script: None,
        matched: Vec::new(),
    };
    for (i, r) in rules.rules.iter().enumerate() {
        if !r.matches(n) {
            continue;
        }
        out.matched.push(i);
        if let Some(t) = r.timeout_ms {
            // First timeout override wins.
            if out.timeout_ms == n.timeout_ms {
                out.timeout_ms = t;
            }
        }
        if r.silent {
            out.silent = true;
        }
        if out.script.is_none() {
            out.script = r.script.clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notif() -> Notification {
        Notification::new("firefox", "Download complete")
    }

    #[test]
    fn substring_match_case_insensitive() {
        // Arrange
        let mut n = notif();
        n.body = "file ready".into();
        let rule = Rule {
            app: Some("FIRE".into()),
            match_summary: Some("download".into()),
            urgency: None,
            category: None,
            timeout_ms: None,
            silent: false,
            script: None,
        };
        // Act + Assert
        assert!(rule.matches(&n));
    }

    #[test]
    fn urgency_and_category_filters() {
        // Arrange
        let mut n = notif();
        n.urgency = Urgency::Critical;
        n.category = Some("device".into());
        let rule = Rule {
            app: None,
            match_summary: None,
            urgency: Some(Urgency::Critical),
            category: Some("DEVICE".into()),
            timeout_ms: None,
            silent: false,
            script: None,
        };
        // Act + Assert
        assert!(rule.matches(&n));
    }

    #[test]
    fn apply_first_timeout_wins() {
        // Arrange
        let mut n = notif();
        n.timeout_ms = 5000;
        let rs = RuleSet {
            rules: vec![
                Rule {
                    app: Some("fire".into()),
                    match_summary: None,
                    urgency: None,
                    category: None,
                    timeout_ms: Some(1000),
                    silent: false,
                    script: None,
                },
                Rule {
                    app: None,
                    match_summary: None,
                    urgency: None,
                    category: None,
                    timeout_ms: Some(2000),
                    silent: true,
                    script: Some(vec!["notify-send".into()]),
                },
            ],
        };
        // Act
        let out = apply(&rs, &n);
        // Assert — first timeout wins, silent+script from second
        assert_eq!(out.timeout_ms, 1000);
        assert!(out.silent);
        assert_eq!(out.script, Some(vec!["notify-send".to_string()]));
        assert_eq!(out.matched, vec![0, 1]);
    }

    #[test]
    fn no_match_keeps_defaults() {
        // Arrange
        let rs = RuleSet {
            rules: vec![Rule {
                app: Some("other".into()),
                match_summary: None,
                urgency: None,
                category: None,
                timeout_ms: Some(1),
                silent: true,
                script: None,
            }],
        };
        // Act
        let out = apply(&rs, &notif());
        // Assert
        assert_eq!(out.timeout_ms, 0);
        assert!(!out.silent);
        assert!(out.matched.is_empty());
    }
}
