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
crates/dbc       DBC reader and signal decoding (encoding planned)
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

## Hardware

PEAK PCAN adapters (PCAN-USB, PCAN-USB Pro FD) are supported on Windows through the PCAN-Basic API, for **classic CAN only** for now: CAN FD (including on the Pro FD) comes later.

1. Install the PEAK drivers (https://www.peak-system.com): they provide `PCANBasic.dll`, loaded from the system directories (not from `PATH`). Without it, only the virtual bus is available and PCAN channels fail with `PCANBasic.dll not found: install the PEAK drivers`.
2. List the attached channels:

   ```sh
   busgenius list
   ```

3. Record from a channel (classic CAN; bit rates 125k, 250k, 500k, 1M):

   ```sh
   busgenius record -o capture.bglog --interface pcan:usb1 --bitrate 250000 --duration 60
   busgenius info capture.bglog
   ```

4. Print the frames in candump log format (timestamps relative to the start of the recording), or convert the recording to a `.log` file readable by can-utils, python-can or SavvyCAN:

   ```sh
   busgenius dump capture.bglog
   busgenius dump capture.bglog -o capture.log
   ```

   Use `-o` rather than `> capture.log` in Windows PowerShell 5.1: its `>` redirection writes UTF-16, which other tools cannot read. Lost frames and damaged files are reported on stderr, so the `.log` file only contains frames.

Bench procedures and validation results: [docs/bench/pcan.md](docs/bench/pcan.md) (in French).

## Desktop app

Desktop app (Tauri v2 + React): live CAN trace. It connects to the virtual bus or a PCAN adapter and shows a scrolling trace (pause/resume, wheel and slider navigation) and a fixed view with one line per ID (period, count, age, optional highlight of changed bytes, sort and search), in a workspace of movable panels: drag a panel by its tab to dock it beside or into another one, resize, close and reopen it from the + Panel menu; the layout is kept from one launch to the next. Filters (ID list to hide or show only, mask, format, direction, frame types, channels) can be turned on and off and saved under a name. The top bar shows frames/s and the bus state; the status bar shows the counters (received, lost, overruns, error frames). The app sends no frames; the adapter still acknowledges frames on the bus unless Listen only is checked.

Prerequisites: Node.js 24, pnpm via corepack (`corepack enable`), Rust stable and the Tauri v2 platform prerequisites (see above).

```sh
cd app
pnpm install
pnpm tauri dev
```

For performance checks use `pnpm tauri dev --release` (optimized Rust; the debug build is much slower).

Front-end code in `app/src` is grouped by feature: `features/<name>` (connection, filters, status, trace) holds what only that feature uses, while `components/ui`, `hooks` and `lib` hold what is shared. Tests sit next to the file they test.

Saved filters are kept in the app's local storage for now, so they stay on this machine and are not shared between `pnpm tauri dev` and the built app (see [ADR-0002](docs/adr/0002-filtres-enregistres.md), in French).

The trace keeps the last 1 000 000 frames. Validation results and the manual checklist: [docs/bench/m2-app.md](docs/bench/m2-app.md) (in French).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
