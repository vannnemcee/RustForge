# Contributing to RustForge Engine

Thank you for your interest in contributing to **RustForge Engine**.

## Before You Start

Read the mandatory project documentation in this order before making any changes:

1. `README.md` — Project overview and build instructions.
2. `RULES.md` — Permanent coding, architecture, testing, and documentation rules.
3. `POINT.md` — Current project state, active milestone, and known issues.
4. `ROADMAP.md` — Milestone plan and priorities.
5. `TODO.md` — Active task tracker.
6. `docs/ARCHITECTURE.md` and `docs/DECISIONS.md` — Crate boundaries and design rationale.

## Development Workflow

1. Work on one milestone or focused task at a time.
2. Keep crate boundaries clean and avoid circular dependencies.
3. Write unit and integration tests for new functionality.
4. Verify your changes before opening a pull request or completing a session:
   - `cargo check --workspace`
   - `cargo test --workspace`
   - `cargo build --workspace`
   - `cargo clippy --workspace --all-targets`
5. Update `POINT.md`, `TODO.md`, `ROADMAP.md`, `CHANGELOG.md`, and relevant `docs/` files whenever behavior or architecture changes.

## Code Quality Standards

- Write idiomatic Rust (`edition = 2024`).
- Avoid `unsafe` code unless strictly necessary and explicitly justified.
- Never submit placeholder or fake UI/engine functionality.
- Resolve compiler and Clippy warnings before merging.
- Document public APIs with Rust doc comments (`///`).
