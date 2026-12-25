---
name: sigmaos-notify-maintenance
description: " Maintenance rules, current status, competitor gap analysis, and verification gates for SigmaOS-notify."
---

# SigmaOS-notify Maintenance & Parity Skill

Use this skill whenever modifying `SigmaOS-notify` code, manifests, tests, or documentation.

## 1. Current Component Status (Observed)

- **Component:** `SigmaOS-notify` · **Version:** `0.1.0` · **Language:** `Rust` · **Maturity:** `Beta` (implemented engine; see STATUS.md)
- **Source Files:** 7 (~1125 LOC) · **Dedicated Test Files:** unit tests in-module
- **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes
- **Contract:** `COMPONENT.toml` `[contract]` declares provides/depends_on
- **Test Evidence:** 15 unit tests; e2e send/daemon/history verified

## 2. Source of Truth

- `COMPONENT.toml`: component contract once implemented.
- `AGENTS.md`: fleet rules (minimal variant — see SigmaOS-meta AGENTS.md for the full baseline).
- Key source files: `src/lib.rs` + engine modules under `src/`

## 3. Domain Rules & Open-Source OS Parity (notification daemon/client)

- **Competitor Parity Benchmarks (Internal Reference Only):** freedesktop notification spec, Dunst/Mako conventions, urgency levels, persistence policy
- **SigmaOS Core Mandates:**
  - **No Demo & No Stub:** the implementation is complete — extend it with real, tested features; never add stubs or placeholder logic.
  - **SigmaOS Identity Only:** never leak upstream/external project names into shipped code, comments, or UI. Maintain `GPL-3.0-or-later`.
  - **SOLID, GRASP & Systems Discipline:** Single Responsibility, Interface Segregation, Separation of Mechanism & Policy, Fail-Fast, Secure Defaults, DRY/KISS/YAGNI.
  - **Git & Security Hygiene:** single `main` branch (feature branches only for isolated tests, merged after passing), zero hardcoded secrets.
- **Domain-Specific Rules:**
  - freedesktop notification spec conventions
  - Keep library logic decoupled from CLI/GUI entry points; test AAA + FIRST.

## 4. Known Gaps & Competitor Parity Checklist

- [ ] Next milestone: D-Bus Notifications binding, OSD popup backend, systemd unit.
- [ ] Keep `COMPONENT.toml` maturity/test_evidence truthful as features land.
- [ ] Extend AAA test coverage for each new engine module.

## 5. Mandatory Verification Gate

Run these checks before committing or marking any change done (never report a check as passing unless run on the final tree):

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```
