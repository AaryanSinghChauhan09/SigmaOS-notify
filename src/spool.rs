//! Filesystem spool transport — interim channel until a D-Bus binding lands.
//!
//! Clients write `<id>.json` notification files into the spool `in/` dir;
//! the daemon polls, applies rules, records history, and moves files to
//! `done/` or `failed/`. Atomic via tmp+rename on both sides.

use crate::notification::Notification;
use crate::NotifyError;
use std::fs;
use std::path::{Path, PathBuf};

/// Spool directory layout under a root.
pub struct Spool {
    /// Root dir (contains `in/`, `done/`, `failed/`).
    pub root: PathBuf,
}

impl Spool {
    /// Open/create the spool layout.
    pub fn open(root: &Path) -> Result<Self, NotifyError> {
        for sub in ["in", "done", "failed"] {
            fs::create_dir_all(root.join(sub))?;
        }
        Ok(Self {
            root: root.to_path_buf(),
        })
    }

    /// Client: enqueue a notification; returns the spool filename.
    pub fn send(&self, n: &Notification) -> Result<PathBuf, NotifyError> {
        n.validate()?;
        let name = format!(
            "{}-{}.json",
            n.app_name.replace('/', "_"),
            std::process::id()
        );
        let tmp = self.root.join("in").join(format!(".tmp-{name}"));
        let dst = self.root.join("in").join(&name);
        fs::write(&tmp, serde_json::to_vec_pretty(n)?)?;
        fs::rename(&tmp, &dst)?;
        Ok(dst)
    }

    /// Daemon: list pending spool files (sorted for determinism).
    pub fn pending(&self) -> Result<Vec<PathBuf>, NotifyError> {
        let mut out = Vec::new();
        for e in fs::read_dir(self.root.join("in"))? {
            let p = e?.path();
            let hidden = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with('.'))
                .unwrap_or(false);
            if !hidden && p.extension().and_then(|s| s.to_str()) == Some("json") {
                out.push(p);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Daemon: mark a spool file processed (or failed).
    pub fn finish(&self, src: &Path, ok: bool) -> Result<(), NotifyError> {
        let sub = if ok { "done" } else { "failed" };
        let name = src
            .file_name()
            .ok_or(NotifyError::Invalid("spool path has no filename"))?;
        fs::rename(src, self.root.join(sub).join(name))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("notify-spool-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn send_then_pending_then_finish() {
        // Arrange
        let d = tmpdir("flow");
        let s = Spool::open(&d).unwrap();
        let n = Notification::new("testapp", "hello");
        // Act
        s.send(&n).unwrap();
        let pending = s.pending().unwrap();
        // Assert
        assert_eq!(pending.len(), 1);
        s.finish(&pending[0], true).unwrap();
        assert!(s.pending().unwrap().is_empty());
        assert_eq!(fs::read_dir(d.join("done")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn invalid_notification_rejected() {
        // Arrange
        let d = tmpdir("invalid");
        let s = Spool::open(&d).unwrap();
        let mut n = Notification::new("", "x");
        n.summary = String::new();
        // Act + Assert
        assert!(s.send(&n).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tmp_files_not_pending() {
        // Arrange
        let d = tmpdir("tmp");
        let s = Spool::open(&d).unwrap();
        fs::write(d.join("in/.tmp-x.json"), "{}").unwrap();
        s.send(&Notification::new("a", "b")).unwrap();
        // Act + Assert — hidden tmp file excluded, real one pending
        let pending = s.pending().unwrap();
        assert_eq!(pending.len(), 1);
        assert!(!pending[0].to_string_lossy().contains(".tmp-"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
