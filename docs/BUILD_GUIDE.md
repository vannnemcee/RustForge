# RustForge Engine — Build & Export Guide

> **Status:** Workspace Build Active (Milestone 1); Standalone Game Export Pipeline Planned (Milestone 15)
> **Last Updated:** 2026-12-25

---

## 1. Building the Engine Workspace (Verified)

### Requirements
- Rust `1.85+` (verified with `rustc 1.100.1`, `cargo 1.100.1`)
- Windows 10/11 (primary verified development OS)

### Windows Toolchain Notes (Verified for Milestone 2)
- Verified on `stable-x86_64-pc-windows-gnu` paired with **WinLibs MinGW-w64 (POSIX, MSVCRT)** (`winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT`) for `dlltool.exe` + `as.exe` (`raw-dylib` support required by `windows-sys`, `libloading`, and `parking_lot_core`).
- `.cargo/config.toml` sets `rustflags = ["-C", "link-self-contained=yes"]` for `x86_64-pc-windows-gnu` so Rust's self-contained linker avoids MinGW GCC path-quoting issues when WinLibs is installed under a Windows user directory containing spaces.
- Alternatively, `stable-x86_64-pc-windows-msvc` with Visual Studio C++ Build Tools works out of the box on Windows.
- Note: Restart any PowerShell terminal opened before installing WinLibs so the updated `PATH` is picked up.
- Root `Cargo.toml` configures `[profile.dev]` (`debug = "line-tables-only"`, external packages `debug = false` and `opt-level = 1`) to keep `target/` compact (~1.4 GB instead of 6+ GB) and keep real-time debug frame rates high.
- To run Clippy locally, install the component with: `rustup component add clippy`.

### Standard Verification Commands

```powershell
# Fast compilation check across all 14 crates
cargo check --workspace

# Run unit and integration tests across all crates
cargo test --workspace

# Build debug artifacts
cargo build --workspace

# Build optimized release artifacts
cargo build --workspace --release

# Run Clippy static analysis
cargo clippy --workspace --all-targets
```

---

## 2. Standalone Game Export Pipeline (Planned — Milestone 15)

The export pipeline (`rustforge-project` + `rustforge-runtime`) is planned to support:

- Build configuration profiles (Debug / Release, target platform, entry scene).
- Asset packaging and validation.
- Standalone runtime binary bundling.
- Structured build logs and actionable error reporting in the Editor Console.

### Target Platform Support Status

| Platform | Status | Notes |
| :--- | :--- | :--- |
| Windows Desktop (`.exe`) | Planned (Milestone 15) | First export target; will only be marked supported after an end-to-end exported build is verified. |
| Linux Desktop | Future Extension | Planned after Windows export is stable and verified. |
