//! Append-only JSONL notification history with a size cap.

use crate::notification::Notification;
use crate::NotifyError;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// On-disk history record.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HistoryEntry {
    /// When recorded (unix seconds).
    pub ts: u64,
    /// Whether the popup was shown (false = silenced by rules).
    pub shown: bool,
    /// The notification.
    pub notification: Notification,
}

/// File-backed history store.
pub struct History {
    path: PathBuf,
    cap: usize,
}

impl History {
    /// Open (or create) a history file; `cap` bounds retained entries.
    pub fn open(path: &Path, cap: usize) -> Result<Self, NotifyError> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        Ok(Self {
            path: path.to_path_buf(),
            cap: cap.max(1),
        })
    }

    /// Append an entry; enforces the cap by rewriting when over 2× cap.
    pub fn record(&mut self, entry: &HistoryEntry) -> Result<(), NotifyError> {
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(f, "{}", serde_json::to_string(entry)?)?;
        drop(f);
        self.maybe_compact()?;
        Ok(())
    }

    /// Read entries newest-first.
    pub fn entries(&self, limit: usize) -> Result<Vec<HistoryEntry>, NotifyError> {
        let Ok(f) = fs::File::open(&self.path) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for line in BufReader::new(f).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<HistoryEntry>(&line) {
                Ok(e) => out.push(e),
                Err(_) => continue, // tolerate partial/corrupt tail line
            }
        }
        out.reverse();
        out.truncate(limit);
        Ok(out)
    }

    fn maybe_compact(&self) -> Result<(), NotifyError> {
        let count = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        // Cheap heuristic: rewrite when file exceeds ~cap*512 bytes.
        if count < (self.cap * 512) as u64 {
            return Ok(());
        }
        let entries = self.entries(usize::MAX)?;
        if entries.len() <= self.cap {
            return Ok(());
        }
        let keep: Vec<_> = entries.into_iter().take(self.cap).collect();
        let tmp = self.path.with_extension("tmp");
        {
            let mut f = fs::File::create(&tmp)?;
            // entries are newest-first; write oldest-first for append sanity
            for e in keep.iter().rev() {
                writeln!(f, "{}", serde_json::to_string(e)?)?;
            }
        }
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("notify-hist-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn record_and_read_newest_first() {
        // Arrange
        let d = tmpdir("order");
        let mut h = History::open(&d.join("history.jsonl"), 100).unwrap();
        for i in 0..3u64 {
            h.record(&HistoryEntry {
                ts: 1000 + i,
                shown: true,
                notification: Notification::new("app", format!("n{i}")),
            })
            .unwrap();
        }
        // Act
        let entries = h.entries(10).unwrap();
        // Assert
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].notification.summary, "n2");
        assert_eq!(entries[2].notification.summary, "n0");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cap_enforced_on_compact() {
        // Arrange — small cap, enough bytes to trigger compaction
        let d = tmpdir("cap");
        let mut h = History::open(&d.join("history.jsonl"), 2).unwrap();
        for i in 0..10u64 {
            let mut n = Notification::new(
                "app",
                format!("notification number {i} with a fairly long body to inflate size"),
            );
            n.body = "x".repeat(400);
            h.record(&HistoryEntry {
                ts: i,
                shown: true,
                notification: n,
            })
            .unwrap();
        }
        // Act
        let entries = h.entries(100).unwrap();
        // Assert
        assert!(
            entries.len() <= 2,
            "expected <=2 entries, got {}",
            entries.len()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_file_yields_empty() {
        // Arrange
        let d = tmpdir("missing");
        let h = History::open(&d.join("nope.jsonl"), 10).unwrap();
        // Act + Assert
        assert!(h.entries(5).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corrupt_tail_line_tolerated() {
        // Arrange
        let d = tmpdir("corrupt");
        let p = d.join("history.jsonl");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(&p, "{\"ts\":1,\"shown\":true,\"notification\":{\"app_name\":\"a\",\"summary\":\"s\",\"body\":\"\",\"urgency\":\"normal\",\"timeout_ms\":0}}\nGARBAGE\n").unwrap();
        let h = History::open(&p, 10).unwrap();
        // Act
        let entries = h.entries(10).unwrap();
        // Assert
        assert_eq!(entries.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
