# Busgenius

Open source CAN development tool: live trace, transmission, recording, replay, DBC decoding and plots.
Rust backend, Tauri v2 + React/TypeScript UI.

> Status: early development (milestone M0). See [PERIMETRE_MVP.md](PERIMETRE_MVP.md) for the MVP scope (in French).

## Supported platforms (MVP)

- Windows 10/11 x64 (priority)
- Linux x64, macOS 13+ Apple Silicon and Intel (best effort)

## Repository layout

```
crates/core      CAN frame model
crates/drivers   CanInterface trait + drivers (virtual bus)
crates/engine    acquisition engine
crates/dbc       DBC decoding (planned)
crates/logio     native .bglog log format (ASC/BLF/TRC import, ASC/CSV export planned)
crates/cli       `busgenius` command line tool
app/             React UI (Vite)
app/src-tauri    Tauri adapter
docs/adr         architecture decision records
```

## Prerequisites

- Rust stable (installed through `rustup`; the toolchain is pinned by `rust-toolchain.toml`)
- Node.js 24 and pnpm 9
- Platform prerequisites for Tauri v2: https://v2.tauri.app/start/prerequisites/

## Development

```sh
# Rust: format, lint, test
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# CLI demo on the virtual bus
cargo run -p busgenius -- demo --seconds 5

# Record 5 s of the virtual bus to a native log, then inspect it
cargo run -p busgenius --release -- record -o target/demo.bglog --duration 5
cargo run -p busgenius --release -- info target/demo.bglog

# Manual 1 h load test of the acquisition + recording chain (not run in CI)
BUSGENIUS_LOAD_SECS=3600 cargo test -p busgenius-engine --release --test load

# Desktop app
cd app
pnpm install
pnpm tauri dev
```

Front-end checks (in `app/`): `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm format:check`.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
