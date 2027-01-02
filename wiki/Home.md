# SigmaOS-notify

Desktop notifications — daemon, client spool, dunst-style rules engine, append-only history

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-notify`
- **Depends on:** none declared
- **Test evidence:** `15 unit tests; cargo test green; e2e send/daemon/history verified`
- **Next milestone:** D-Bus Notifications binding, OSD popup backend, systemd unit

## Modules

- `daemon`
- `history`
- `notification`
- `rules`
- `spool`

## Overview

Desktop notifications for SigmaOS — a daemon, client spool, dunst-style
rules engine, and append-only history.

Inspired by `dunst`, `mako`, and the freedesktop Desktop Notifications spec.
Transport is a filesystem spool (`in/`/`done/`/`failed/`, atomic tmp+rename)
until a D-Bus binding lands; the notification model already carries spec
fields (`app_name`, `summary`, `urgency`, `timeout_ms`, `actions`) so a
D-Bus frontend can map 1:1.

## Commands

```sh
# client — enqueue a notification
sigmaos-notify send --app firefox --summary "Download complete" \
    --body "ubuntu.iso ready" --urgency normal --timeout 5000

# daemon — poll the spool (run under systemd/your init)
sigmaos-notify daemon --spool /run/sigmaos/notify \
    --history /var/lib/sigmaos/notify/history.jsonl \
    --rules /etc/sigmaos/notify/rules.json \
    --popup 'notify-osd {app}: {summary}'

# one-shot processing (scripts, tests)
sigmaos-notify daemon --once --spool /tmp/spool --history /tmp/h.jsonl

# history
sigmaos-notify history --limit 20
sigmaos-notify history --json

# validate a rules file
sigmaos-notify rules validate /etc/sigmaos/notify/rules.json
```

## Rules

JSON `RuleSet`: ordered rules matching on `app`/`match_summary`
(case-insensitive substrings), `urgency`, `category`. Effects: `timeout_ms`
override (first match wins), `silent` (history-only, no popup), `script`
(argv hook, best-effort, `{app}`/`{summary}`/`{body}` substituted).

```json
{"rules":[
  {"app":"spam","silent":true},
  {"urgency":"critical","timeout_ms":-1},
  {"match_summary":"download","script":["paplay","/usr/share/sounds/done.oga"]}
]}
```

## Build & Test

```sh
cargo build
cargo test            # 15 tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

- **Category:** System
- **Language:** Rust
- **License:** GPL-3.0-or-later
- **Provides:** `sigmaos-notify`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-notify)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
