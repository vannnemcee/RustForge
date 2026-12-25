//! Extensible standalone game build and export pipeline (Windows x64 verified).
//!
//! Validates project configuration and startup scene, builds or locates the standalone
//! `rustforge-player` executable, packages scenes and assets into a self-contained bundle,
//! and produces structured build logs and error reports.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use crate::manager::{Project, sanitize_slug};
use crate::manifest::{PROJECT_MANIFEST_FILENAME, TargetPlatform};

/// Severity tag for a line in [`ExportReport::logs`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportLogLevel {
    /// Normal progress message.
    Info,
    /// Non-fatal warning.
    Warn,
    /// Fatal build or packaging error.
    Error,
}

impl ExportLogLevel {
    /// Short uppercase tag for UI build log display.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// A single structured log entry emitted during export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportLogEntry {
    /// Severity level.
    pub level: ExportLogLevel,
    /// Human-readable message.
    pub message: String,
}

/// Options controlling how [`ExportPipeline::export_project`] locates engine binaries and shared assets.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    /// Workspace root directory containing `Cargo.toml` and `target/`.
    pub workspace_root: PathBuf,
    /// Shared default engine `assets/` directory to bundle when `include_default_assets` is true.
    pub shared_assets_dir: PathBuf,
    /// Optional pre-built player executable path (skips invoking `cargo build` when supplied).
    pub prebuilt_player_binary: Option<PathBuf>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            workspace_root: PathBuf::from("."),
            shared_assets_dir: PathBuf::from("assets"),
            prebuilt_player_binary: None,
        }
    }
}

/// Full outcome, packaged file metrics, and structured build logs from an export run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportReport {
    /// `true` when the standalone bundle was built and packaged without fatal errors.
    pub success: bool,
    /// Target export platform requested.
    pub target_platform: TargetPlatform,
    /// Directory containing the exported standalone game bundle.
    pub output_dir: PathBuf,
    /// Full path to the exported standalone executable (when successful).
    pub executable_path: PathBuf,
    /// Number of files packaged into the bundle (including executable, manifest, scenes, assets).
    pub files_packaged: usize,
    /// Total size of packaged bundle in bytes.
    pub total_bytes: u64,
    /// Chronological build & packaging log entries.
    pub logs: Vec<ExportLogEntry>,
    /// Fatal error summary if `success == false`.
    pub error: Option<String>,
}

impl ExportReport {
    fn new(target_platform: TargetPlatform, output_dir: PathBuf, executable_path: PathBuf) -> Self {
        Self {
            success: false,
            target_platform,
            output_dir,
            executable_path,
            files_packaged: 0,
            total_bytes: 0,
            logs: Vec::new(),
            error: None,
        }
    }

    fn log_info(&mut self, msg: impl Into<String>) {
        let message = msg.into();
        info!(target: "rustforge_export", "{message}");
        self.logs.push(ExportLogEntry {
            level: ExportLogLevel::Info,
            message,
        });
    }

    fn log_warn(&mut self, msg: impl Into<String>) {
        let message = msg.into();
        warn!(target: "rustforge_export", "{message}");
        self.logs.push(ExportLogEntry {
            level: ExportLogLevel::Warn,
            message,
        });
    }

    fn fail(&mut self, msg: impl Into<String>) {
        let message = msg.into();
        error!(target: "rustforge_export", "{message}");
        self.logs.push(ExportLogEntry {
            level: ExportLogLevel::Error,
            message: message.clone(),
        });
        self.error = Some(message);
        self.success = false;
    }
}

/// Standalone game export pipeline packaging the RustForge runtime executable, project
/// manifest, scenes, and assets into a distributable directory.
pub struct ExportPipeline;

impl ExportPipeline {
    /// Exports `project` according to its [`crate::BuildSettings`] and `options`.
    ///
    /// Never panics; all build, validation, and I/O errors are captured cleanly inside
    /// [`ExportReport::logs`] and [`ExportReport::error`].
    #[must_use]
    pub fn export_project(project: &Project, options: &ExportOptions) -> ExportReport {
        let platform = project.manifest.build.target_platform;
        let exe_base = sanitize_slug(&project.manifest.build.executable_name);
        let exe_base = if exe_base.is_empty() {
            "rustforge_game".to_owned()
        } else {
            exe_base
        };

        let platform_dir = match platform {
            TargetPlatform::WindowsX64 => "windows_x64",
            TargetPlatform::LinuxX64 => "linux_x64",
        };
        let output_dir = project
            .root_dir
            .join(&project.manifest.build.output_dir)
            .join(platform_dir);
        let exe_filename = match platform {
            TargetPlatform::WindowsX64 => format!("{exe_base}.exe"),
            TargetPlatform::LinuxX64 => exe_base.clone(),
        };
        let executable_path = output_dir.join(&exe_filename);

        let mut report = ExportReport::new(platform, output_dir.clone(), executable_path.clone());
        report.log_info(format!(
            "Starting export for '{}' ({})",
            project.manifest.name,
            platform.label()
        ));

        // Step 1: Validate manifest and startup scene
        if let Err(err) = project.manifest.validate() {
            report.fail(format!("Invalid project manifest: {err}"));
            return report;
        }
        let startup_scene_path = project.resolve_scene_path(&project.manifest.settings.startup_scene);
        if !startup_scene_path.exists() {
            report.fail(format!(
                "Startup scene '{}' does not exist at '{}'",
                project.manifest.settings.startup_scene,
                startup_scene_path.display()
            ));
            return report;
        }
        report.log_info(format!(
            "Validated project manifest and startup scene '{}'",
            project.manifest.settings.startup_scene
        ));

        // Step 2: Verify target platform support honestly
        if platform != TargetPlatform::WindowsX64 {
            report.fail(
                "Linux x64 export is not yet verified on this Windows host; select Windows x64 (.exe).",
            );
            return report;
        }

        // Step 3: Locate or compile standalone `rustforge-player.exe`
        let player_bin = match Self::resolve_player_binary(project, options, &mut report) {
            Some(path) => path,
            None => return report,
        };

        // Step 4: Prepare clean output bundle directory
        if output_dir.exists() {
            if let Err(err) = std::fs::remove_dir_all(&output_dir) {
                report.fail(format!(
                    "Failed to clean previous export directory '{}': {err}",
                    output_dir.display()
                ));
                return report;
            }
        }
        if let Err(err) = std::fs::create_dir_all(&output_dir) {
            report.fail(format!(
                "Failed to create export directory '{}': {err}",
                output_dir.display()
            ));
            return report;
        }

        // Step 5: Copy standalone runtime executable
        match std::fs::copy(&player_bin, &executable_path) {
            Ok(bytes) => {
                report.files_packaged += 1;
                report.total_bytes += bytes;
                report.log_info(format!(
                    "Packaged standalone executable '{}' ({:.2} MB)",
                    exe_filename,
                    bytes as f64 / (1024.0 * 1024.0)
                ));
            }
            Err(err) => {
                report.fail(format!(
                    "Failed to copy player binary from '{}' to '{}': {err}",
                    player_bin.display(),
                    executable_path.display()
                ));
                return report;
            }
        }

        // Step 6: Package project manifest (`rustforge.ron`)
        let bundled_manifest = output_dir.join(PROJECT_MANIFEST_FILENAME);
        if let Err(err) = project.manifest.save_to_file(&bundled_manifest) {
            report.fail(format!("Failed to write bundled manifest: {err}"));
            return report;
        }
        let manifest_len = std::fs::metadata(&bundled_manifest).map_or(0, |m| m.len());
        report.files_packaged += 1;
        report.total_bytes += manifest_len;
        report.log_info("Packaged project manifest (rustforge.ron)");

        // Step 7: Package project scenes/
        let bundled_scenes = output_dir.join("scenes");
        match copy_dir_recursive(&project.scenes_dir(), &bundled_scenes) {
            Ok((count, bytes)) => {
                report.files_packaged += count;
                report.total_bytes += bytes;
                report.log_info(format!("Packaged {count} project scene file(s)"));
            }
            Err(err) => {
                report.fail(format!("Failed to package project scenes: {err}"));
                return report;
            }
        }

        // Step 7b: Package project ForgeScript scripts/ (if present)
        if project.scripts_dir().exists() {
            let bundled_scripts = output_dir.join("scripts");
            match copy_dir_recursive(&project.scripts_dir(), &bundled_scripts) {
                Ok((count, bytes)) => {
                    report.files_packaged += count;
                    report.total_bytes += bytes;
                    if count > 0 {
                        report.log_info(format!("Packaged {count} ForgeScript (.rf) file(s)"));
                    }
                }
                Err(err) => {
                    report.log_warn(format!("Could not copy some project scripts: {err}"));
                }
            }
        }

        // Step 8: Package shared default assets (if enabled) and project-specific assets
        let bundled_assets = output_dir.join("assets");
        if project.manifest.build.include_default_assets && options.shared_assets_dir.exists() {
            match copy_dir_recursive(&options.shared_assets_dir, &bundled_assets) {
                Ok((count, bytes)) => {
                    report.files_packaged += count;
                    report.total_bytes += bytes;
                    report.log_info(format!("Packaged {count} shared engine asset file(s)"));
                }
                Err(err) => {
                    report.log_warn(format!("Could not copy some shared assets: {err}"));
                }
            }
        }
        if project.assets_dir().exists() {
            match copy_dir_recursive(&project.assets_dir(), &bundled_assets) {
                Ok((count, bytes)) => {
                    report.files_packaged += count;
                    report.total_bytes += bytes;
                    if count > 0 {
                        report.log_info(format!("Packaged {count} project-specific asset file(s)"));
                    }
                }
                Err(err) => {
                    report.fail(format!("Failed to package project assets: {err}"));
                    return report;
                }
            }
        }

        report.success = true;
        report.log_info(format!(
            "Export succeeded! {} files ({:.2} MB) -> {}",
            report.files_packaged,
            report.total_bytes as f64 / (1024.0 * 1024.0),
            executable_path.display()
        ));

        // Persist export summary inside the output directory
        if let Ok(summary_ron) =
            ron::ser::to_string_pretty(&report, ron::ser::PrettyConfig::default())
        {
            let _ = std::fs::write(output_dir.join("export_report.ron"), summary_ron);
        }

        report
    }

    fn resolve_player_binary(
        project: &Project,
        options: &ExportOptions,
        report: &mut ExportReport,
    ) -> Option<PathBuf> {
        if let Some(prebuilt) = &options.prebuilt_player_binary {
            if prebuilt.exists() {
                report.log_info(format!(
                    "Using prebuilt player binary '{}'",
                    prebuilt.display()
                ));
                return Some(prebuilt.clone());
            }
            report.fail(format!(
                "Prebuilt player binary not found at '{}'",
                prebuilt.display()
            ));
            return None;
        }

        let profile_dir = if project.manifest.build.release_mode {
            "release"
        } else {
            "debug"
        };
        let expected_bin = options
            .workspace_root
            .join("target")
            .join(profile_dir)
            .join("rustforge-player.exe");

        report.log_info(format!(
            "Building standalone runtime binary (cargo build --offline -p rustforge-runtime --bin rustforge-player{})...",
            if project.manifest.build.release_mode {
                " --release"
            } else {
                ""
            }
        ));

        let mut cmd = Command::new("cargo");
        cmd.current_dir(&options.workspace_root)
            .arg("build")
            .arg("--offline")
            .arg("-p")
            .arg("rustforge-runtime")
            .arg("--bin")
            .arg("rustforge-player");
        if project.manifest.build.release_mode {
            cmd.arg("--release");
        }

        match cmd.output() {
            Ok(output) => {
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let snippet: String = stderr.lines().take(12).collect::<Vec<_>>().join("\n");
                    report.fail(format!(
                        "Cargo build failed (exit {:?}):\n{snippet}",
                        output.status.code()
                    ));
                    return None;
                }
                if !expected_bin.exists() {
                    report.fail(format!(
                        "Cargo build succeeded but '{}' was not found",
                        expected_bin.display()
                    ));
                    return None;
                }
                report.log_info("Standalone runtime binary compiled successfully");
                Some(expected_bin)
            }
            Err(err) => {
                // If cargo isn't on PATH inside a packaged environment, fall back to an existing built binary
                if expected_bin.exists() {
                    report.log_warn(format!(
                        "Could not invoke cargo ({err}); reusing existing built player at '{}'",
                        expected_bin.display()
                    ));
                    Some(expected_bin)
                } else {
                    report.fail(format!("Failed to execute cargo build: {err}"));
                    None
                }
            }
        }
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<(usize, u64)> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    if !src.exists() {
        return Ok((0, 0));
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_name = entry.file_name();
        if file_name.to_str().is_some_and(|n| n.starts_with('.')) {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&file_name);
        if src_path.is_dir() {
            let (c, b) = copy_dir_recursive(&src_path, &dst_path)?;
            files += c;
            bytes += b;
        } else {
            let copied = std::fs::copy(&src_path, &dst_path)?;
            files += 1;
            bytes += copied;
        }
    }
    Ok((files, bytes))
}

#[cfg(test)]
mod tests {
    use rustforge_core::WorkspaceMode;
    use rustforge_scene::{GameObjectKind, Scene};

    use super::*;
    use crate::manager::ProjectManager;

    #[test]
    fn exports_windows_bundle_with_executable_manifest_scenes_and_assets() {
        let temp_root = std::env::temp_dir().join("rustforge_export_pipeline_test");
        let _ = std::fs::remove_dir_all(&temp_root);
        let projects_root = temp_root.join("projects");
        let shared_assets = temp_root.join("shared_assets");
        std::fs::create_dir_all(shared_assets.join("shaders")).expect("mkdir shaders");
        std::fs::write(shared_assets.join("shaders").join("test.wgsl"), "// shader")
            .expect("write shader");

        let fake_exe = temp_root.join("fake_player.exe");
        std::fs::write(&fake_exe, b"MZ-FAKE-PLAYER").expect("write fake exe");

        let mut starter = Scene::new("Export Starter", WorkspaceMode::Mode3D);
        let _ = starter.create_object("Cube", GameObjectKind::Cube3D);
        starter.update_global_transforms();

        let project = ProjectManager::create_project(
            &projects_root,
            "Demo Game",
            "Evan",
            WorkspaceMode::Mode3D,
            Some(&starter),
        )
        .expect("create project");

        let report = ExportPipeline::export_project(
            &project,
            &ExportOptions {
                workspace_root: temp_root.clone(),
                shared_assets_dir: shared_assets,
                prebuilt_player_binary: Some(fake_exe),
            },
        );

        assert!(report.success, "export failed: {:?}", report.error);
        assert!(report.executable_path.exists());
        assert!(report.output_dir.join(PROJECT_MANIFEST_FILENAME).exists());
        assert!(report.output_dir.join("scenes").join("main.ron").exists());
        assert!(
            report
                .output_dir
                .join("assets")
                .join("shaders")
                .join("test.wgsl")
                .exists()
        );
        assert!(report.files_packaged >= 4);

        let _ = std::fs::remove_dir_all(&temp_root);
    }

    #[test]
    fn rejects_unverified_linux_export_cleanly() {
        let temp_root = std::env::temp_dir().join("rustforge_export_linux_reject_test");
        let _ = std::fs::remove_dir_all(&temp_root);

        let mut project = ProjectManager::create_project(
            &temp_root,
            "Linux Test",
            "Evan",
            WorkspaceMode::Mode2D,
            None,
        )
        .expect("create project");
        project.manifest.build.target_platform = TargetPlatform::LinuxX64;

        let report = ExportPipeline::export_project(&project, &ExportOptions::default());
        assert!(!report.success);
        assert!(report.error.as_deref().is_some_and(|e| e.contains("Linux")));

        let _ = std::fs::remove_dir_all(&temp_root);
    }
}
