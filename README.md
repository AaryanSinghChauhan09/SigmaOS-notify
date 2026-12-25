# SigmaOS-notify

Desktop notification component for SigmaOS — notification daemon, client API, and history

- **Category:** System
- **Engine:** component
- **Tier:** 1
- **Language:** Rust
- **Provides:** sigmaos-notify

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Contract

This component declares its interface in `COMPONENT.toml`:

- `provides` — capabilities other components may depend on
- `depends_on` — component names this component requires

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
