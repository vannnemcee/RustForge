# RustForge Engine — Build & Export Guide

> **Status:** Windows x64 Standalone `.exe` Export Pipeline Active & Verified (Milestone 15)
> **Last Updated:** 2026-12-25

---

## 1. Building the Engine Workspace

```powershell
# Type-check all 14 workspace crates
cargo check --workspace

# Run all unit tests
cargo test --workspace

# Build editor (`rustforge.exe`) and standalone player (`rustforge-player.exe`)
cargo build --workspace
```

---

## 2. Exporting a Standalone Windows Game

### From the Visual Editor
1. Open your project (`Project -> Open Project...` or use the default project).
2. Open **`Project -> Build & Export Game...`** (or **`File -> Build & Export Game...`**).
3. Configure **Executable Name**, **Output Folder**, **Target Platform** (`Windows x64 (.exe)`), **Build Profile** (Fast Debug vs Release Optimized), and **Asset Packaging**.
4. Click **`Export Standalone Game`** — build progress, file counts, bundle size, and any errors appear immediately in the log viewer.

### From the Command Line
```powershell
# Export a project directly into <project>/builds/windows_x64/
cargo run -p rustforge-editor -- --export projects/default_project

# Run the exported standalone Windows game executable directly!
.\projects\default_project\builds\windows_x64\default_project.exe
```

---

## 3. Exported Bundle Layout

```text
<project>/builds/windows_x64/
├── <executable_name>.exe    # Standalone RustForge player (zero egui editor overhead)
├── rustforge.ron            # Project window, startup scene, and audio settings
├── export_report.ron        # Structured export summary and build logs
├── scenes/                  # All packaged project scenes
│   └── main.ron
└── assets/                  # Packaged project + shared engine models, sprites, audio, shaders
```

---

## 4. Platform Verification Status

- **Windows x64 (`.exe`):** **Verified** — built, packaged, and executed standalone on Windows with Vulkan GPU rendering (`wgpu 24`), Rapier2D/Rapier3D physics, and Kira CPAL audio.
- **Linux x64:** **Planned** — cross-compilation from Windows is intentionally rejected with a clear message until verified on a Linux host.
