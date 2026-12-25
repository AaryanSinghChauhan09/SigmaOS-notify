//! Daemon engine — poll the spool, apply rules, record history, dispatch popups.

use crate::history::{History, HistoryEntry};
use crate::notification::Notification;
use crate::rules::{self, RuleSet};
use crate::spool::Spool;
use crate::NotifyError;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// What the daemon did with one notification.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Processed {
    /// Spool file path.
    pub file: String,
    /// Notification id (spool-assigned or 0).
    pub id: u64,
    /// Whether popup was shown.
    pub shown: bool,
    /// Whether rules silenced it.
    pub silent: bool,
    /// Effective timeout.
    pub timeout_ms: i32,
}

/// Poll once: process every pending spool file. Returns per-file outcomes.
pub fn poll_once(
    spool: &Spool,
    rules: &RuleSet,
    history: &mut History,
    popup_cmd: Option<&[String]>,
) -> Result<Vec<Processed>, NotifyError> {
    let mut out = Vec::new();
    for path in spool.pending()? {
        let result = process_file(&path, spool, rules, history, popup_cmd);
        match result {
            Ok(p) => {
                spool.finish(&path, true)?;
                out.push(p);
            }
            Err(e) => {
                eprintln!("notify: failed to process {}: {e}", path.display());
                let _ = spool.finish(&path, false);
            }
        }
    }
    Ok(out)
}

fn process_file(
    path: &Path,
    spool: &Spool,
    rules: &RuleSet,
    history: &mut History,
    popup_cmd: Option<&[String]>,
) -> Result<Processed, NotifyError> {
    let _ = spool;
    let bytes = std::fs::read(path)?;
    let mut n: Notification = serde_json::from_slice(&bytes)?;
    n.validate()?;
    if n.id == 0 {
        n.id = now_secs();
    }
    let outcome = rules::apply(rules, &n);
    let shown = !outcome.silent;
    if shown {
        if let Some(cmd) = popup_cmd {
            run_popup(cmd, &n)?;
        }
    }
    if let Some(script) = &outcome.script {
        run_script(script, &n)?;
    }
    history.record(&HistoryEntry {
        ts: now_secs(),
        shown,
        notification: n.clone(),
    })?;
    Ok(Processed {
        file: path.display().to_string(),
        id: n.id,
        shown,
        silent: outcome.silent,
        timeout_ms: outcome.timeout_ms,
    })
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn run_popup(cmd: &[String], n: &Notification) -> Result<(), NotifyError> {
    // Popup command template: argv with {summary}/{app}/{body} substituted.
    let argv: Vec<String> = cmd
        .iter()
        .map(|a| {
            a.replace("{summary}", &n.summary)
                .replace("{app}", &n.app_name)
                .replace("{body}", &n.body)
        })
        .collect();
    let status = Command::new(&argv[0])
        .args(&argv[1..])
        .status()
        .map_err(NotifyError::Io)?;
    if !status.success() {
        return Err(NotifyError::Invalid("popup command failed"));
    }
    Ok(())
}

fn run_script(script: &[String], n: &Notification) -> Result<(), NotifyError> {
    let argv: Vec<String> = script
        .iter()
        .map(|a| {
            a.replace("{summary}", &n.summary)
                .replace("{app}", &n.app_name)
                .replace("{body}", &n.body)
        })
        .collect();
    let _ = Command::new(&argv[0]).args(&argv[1..]).status();
    Ok(()) // scripts are best-effort hooks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notification::Urgency;
    use crate::spool::Spool;
    use std::path::PathBuf;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("notify-daemon-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn setup(tag: &str) -> (PathBuf, Spool, History) {
        let d = tmpdir(tag);
        let spool = Spool::open(&d.join("spool")).unwrap();
        let hist = History::open(&d.join("history.jsonl"), 100).unwrap();
        (d, spool, hist)
    }

    #[test]
    fn poll_processes_and_records() {
        // Arrange
        let (d, spool, mut hist) = setup("poll");
        let mut n = Notification::new("testapp", "hello world");
        n.body = "details".into();
        spool.send(&n).unwrap();
        // Act
        let out = poll_once(&spool, &RuleSet::default(), &mut hist, None).unwrap();
        // Assert
        assert_eq!(out.len(), 1);
        assert!(out[0].shown);
        assert!(spool.pending().unwrap().is_empty());
        assert_eq!(hist.entries(10).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn silent_rule_skips_popup_but_records() {
        // Arrange
        let (d, spool, mut hist) = setup("silent");
        spool.send(&Notification::new("spam", "ad")).unwrap();
        let rules = RuleSet {
            rules: vec![rules::Rule {
                app: Some("spam".into()),
                match_summary: None,
                urgency: None,
                category: None,
                timeout_ms: None,
                silent: true,
                script: None,
            }],
        };
        // Act — popup cmd that would fail if invoked
        let out = poll_once(&spool, &rules, &mut hist, Some(&["false".to_string()])).unwrap();
        // Assert
        assert!(!out[0].shown);
        assert!(out[0].silent);
        let entries = hist.entries(10).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].shown);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corrupt_file_moved_to_failed() {
        // Arrange
        let (d, spool, mut hist) = setup("corrupt");
        std::fs::write(spool.root.join("in/bad.json"), "not json").unwrap();
        // Act
        let out = poll_once(&spool, &RuleSet::default(), &mut hist, None).unwrap();
        // Assert
        assert!(out.is_empty());
        assert_eq!(
            std::fs::read_dir(d.join("spool/failed")).unwrap().count(),
            1
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn urgency_critical_recorded() {
        // Arrange
        let (d, spool, mut hist) = setup("urgency");
        let mut n = Notification::new("sys", "disk almost full");
        n.urgency = Urgency::Critical;
        spool.send(&n).unwrap();
        // Act
        poll_once(&spool, &RuleSet::default(), &mut hist, None).unwrap();
        // Assert
        let entries = hist.entries(10).unwrap();
        assert_eq!(entries[0].notification.urgency, Urgency::Critical);
        let _ = std::fs::remove_dir_all(&d);
    }
}
