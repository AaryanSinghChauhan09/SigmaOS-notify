# SigmaOS-notify — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-notify` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Desktop notifications — daemon, client spool, dunst-style rules engine, append-only history
- **Working State:** **Implemented — engine + CLI complete**
- **Declared Maturity:** `Beta`
- **Test Evidence:** 15 unit tests (model validation, rule matching/application, JSONL history with cap + corrupt-line tolerance, spool send/pending/finish, daemon poll/silent/corrupt/urgency paths); fmt/clippy clean; e2e verified: send×2 → daemon --once → popup fired for normal, silent rule recorded history-only, corrupt file quarantined to `failed/`
- **Primary Language & Build:** `Rust` (`Cargo.toml`)

## 2. Architecture

- `src/notification.rs` — spec-inspired model (`app_name`, `summary`, `body`, `urgency`, `timeout_ms`, `icon`, `category`, `actions`) + validation.
- `src/rules.rs` — ordered `RuleSet`; case-insensitive substring filters on app/summary, exact urgency/category; first-match-wins timeout, sticky silent, script hooks.
- `src/history.rs` — append-only JSONL store, newest-first reads, byte-heuristic compaction to cap, corrupt-tail tolerance.
- `src/spool.rs` — filesystem transport: clients `send` atomically into `in/`; daemon `pending()`/`finish()` moves to `done/`/`failed/`; hidden tmp files excluded.
- `src/daemon.rs` — `poll_once` pipeline: parse → validate → id-assign → rules → popup (`--popup` argv template) → script hooks → history → quarantine failures.
- `src/main.rs` — `sigmaos-notify` CLI (`send`/`daemon`/`history`/`rules validate`).

## 3. What's next

- D-Bus `org.freedesktop.Notifications` binding (spec mapping is already 1:1-ready).
- systemd user service + `/run/sigmaos/notify` tmpfiles rule for the ISO.
- On-screen-display popup backend (layer-shell layer for the compositor) replacing the `--popup` command hook.
- Notification actions/buttons callback channel back to the sending app.
