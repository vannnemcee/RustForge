# RULES.md — Permanent Development Rules

These rules are **mandatory** for all AI agents and human contributors working on **RustForge Engine**.
Always read `RULES.md` before modifying any file in this repository.

---

## 1. Coding Rules

1. **Idiomatic Rust:** Follow standard Rust idioms, ownership, borrowing, and lifetime best practices (`edition = "2024"`).
2. **No Unnecessary `unsafe`:** Workspace lint `unsafe_code = "deny"` is enforced by default. Never introduce `unsafe` unless strictly unavoidable, narrowly scoped, and documented with a `// SAFETY:` justification.
3. **Meaningful Naming:** Use clear, descriptive names for crates, modules, types, functions, and variables. Avoid cryptic abbreviations.
4. **Maintainable Modularity:** Keep functions and modules focused and readable. Split files cleanly when responsibilities diverge.
5. **Proper Error Handling:** Return typed `Result<T, E>` errors (using `thiserror` in library crates). Never use `.unwrap()` or `.expect()` in production runtime/editor paths where recoverable errors can occur.
6. **Public API Documentation:** Document all public modules, structs, enums, traits, and functions with Rust doc comments (`///` or `//!`).

---

## 2. Architecture Rules

1. **Modular Crate Boundaries:** Never collapse the engine into a single file or monolithic crate. Respect each crate's defined responsibility in `docs/ARCHITECTURE.md`.
2. **Strict Layer Separation:** Keep `rustforge-editor`, `rustforge-runtime`, `rustforge-renderer`, and `rustforge-core` cleanly separated.
3. **Separate 2D & 3D Pipelines:** Keep `rustforge-renderer-2d` and `rustforge-renderer-3d` independent, sharing low-level GPU abstractions through `rustforge-renderer`. Similarly keep `rustforge-physics-2d` and `rustforge-physics-3d` separate.
4. **Reuse Shared Systems:** Share ECS, transforms, input, assets, audio, and project management across both 2D and 3D workflows wherever appropriate.
5. **No Circular Dependencies:** Maintain a strict directed acyclic graph (DAG) of workspace crate dependencies.
6. **Runtime Isolation:** Editor state and Play Mode runtime state must remain strictly isolated so playing a scene never mutates the user's editing scene.
7. **Document Architecture Changes:** Any change to crate boundaries, dependency choices, or core subsystems must be recorded in `docs/DECISIONS.md` and `docs/ARCHITECTURE.md`.

---

## 3. Development Rules

1. **One Milestone at a Time:** Follow the sequential order in `ROADMAP.md`. Do not skip milestones without recording a clear justification in `docs/DECISIONS.md` and `POINT.md`.
2. **Preserve Working Systems:** Do not rewrite working systems without explicit technical justification.
3. **No Fake Functionality:** Never ship fake buttons, stubbed UI actions that silently do nothing, or pseudocode disguised as completed implementations.
4. **No Silent Removals:** Never silently delete or disable existing working features.
5. **Zero Ignored Warnings:** Investigate and resolve all compiler and Clippy warnings before moving forward.
6. **Minimal, Stable Dependencies:** Only add dependencies when needed for the active milestone. Document every dependency choice in `docs/DECISIONS.md`.
7. **Never Claim Untested Work:** Do not mark a task or feature complete until it has been compiled and verified. Never fabricate test results.
8. **Ask Before Destructive Operations:** Never run destructive commands that could overwrite or delete user work without confirmation.
9. **Keep Application Runnable:** Ensure the workspace builds and runs cleanly at the end of every milestone.

---

## 4. Testing & Verification Rules

Before finishing any milestone or significant change:

1. Run `cargo check --workspace`.
2. Run `cargo test --workspace`.
3. Run `cargo build --workspace`.
4. Run `cargo clippy --workspace --all-targets` when available.
5. Manually verify runnable behavior (e.g., running the application entry point, rendering, or interactive flows).
6. Fix all compilation errors, test failures, and warnings before proceeding.

---

## 5. Documentation & Session Continuity Rules

### At the Start of Every Session
1. Read `README.md`, `POINT.md`, `RULES.md`, `ROADMAP.md`, and `TODO.md`.
2. Inspect the existing codebase and check `git status`.
3. Identify the latest verified milestone and remaining tasks before making changes.

### At the End of Every Session
1. Update `POINT.md` with the date, verified progress, technical decisions, known issues, and next recommended task.
2. Update `TODO.md` checkboxes strictly for verified work.
3. Update `ROADMAP.md` when milestone status changes.
4. Update `CHANGELOG.md` for user-visible or architectural changes.
5. Update relevant files under `docs/` so documentation stays strictly synchronized with real code.
6. Never write misleading documentation claiming unimplemented features already exist.
