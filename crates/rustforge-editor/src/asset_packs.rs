//! Real online Starter Assets downloader & package verifier for the RustForge Project Hub,
//! modeled after Unity Hub's prerequisite module/asset installer.
//!
//! Downloads official starter assets directly from the RustForge GitHub repository via
//! native OS `curl` HTTPS on a background thread (zero extra crates, zero `unsafe`,
//! zero fake progress).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use serde::{Deserialize, Serialize};
use tracing::{error, info};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Official raw GitHub base URL hosting RustForge starter assets.
pub const OFFICIAL_ASSETS_BASE_URL: &str =
    "https://raw.githubusercontent.com/vannnemcee/RustForge/main";

/// Local manifest file written inside `assets/` once all required starter packs are downloaded.
pub const STARTER_PACKS_MANIFEST: &str = "assets/.rustforge_starter_packs.ron";

/// Static descriptor for a downloadable RustForge starter asset pack.
#[derive(Debug, Clone, Copy)]
pub struct StarterPackSpec {
    /// Stable identifier persisted in `.rustforge_starter_packs.ron`.
    pub id: &'static str,
    /// Human-readable pack title shown in the Project Hub.
    pub name: &'static str,
    /// Short description of the files inside this pack.
    pub description: &'static str,
    /// Workspace-relative file paths belonging to this pack (also appended to [`OFFICIAL_ASSETS_BASE_URL`]).
    pub files: &'static [&'static str],
}

/// The 4 core starter asset packs required before creating new projects in the Hub.
pub const STARTER_PACKS: &[StarterPackSpec] = &[
    StarterPackSpec {
        id: "sprites_2d",
        name: "2D Sprites Starter Pack",
        description: "Default 2D pixel sprite sheet for 2D Platformer & Top-Down templates.",
        files: &["assets/sprites/default_sheet.png"],
    },
    StarterPackSpec {
        id: "models_3d",
        name: "3D Models Starter Pack (GLB)",
        description: "Sample glTF/GLB binary 3D mesh with PBR material.",
        files: &["assets/models/pyramid.glb"],
    },
    StarterPackSpec {
        id: "audio_sfx",
        name: "Core Audio SFX Pack (WAV)",
        description: "Built-in PCM16 sound effects for jump, bounce, and editor notifications.",
        files: &[
            "assets/audio/jump.wav",
            "assets/audio/bounce.wav",
            "assets/audio/chime.wav",
        ],
    },
    StarterPackSpec {
        id: "shaders_wgsl",
        name: "Core WGSL Shaders Pack",
        description: "2D sprite batching, 3D Cook-Torrance PBR, and procedural skybox shaders.",
        files: &[
            "assets/shaders/sprite_2d.wgsl",
            "assets/shaders/mesh_3d.wgsl",
            "assets/shaders/skybox.wgsl",
        ],
    },
];

/// Returns the total number of individual files across all [`STARTER_PACKS`].
#[must_use]
pub fn total_starter_file_count() -> usize {
    STARTER_PACKS.iter().map(|p| p.files.len()).sum()
}

/// Builds the full HTTPS download URL for a workspace-relative asset path.
#[must_use]
pub fn asset_download_url(base_url: &str, rel_path: &str) -> String {
    let clean_base = base_url.trim_end_matches('/');
    let clean_rel = rel_path.replace('\\', "/");
    let clean_rel = clean_rel.trim_start_matches('/');
    format!("{clean_base}/{clean_rel}")
}

/// Persisted record of verified downloaded starter packs (`assets/.rustforge_starter_packs.ron`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledPacksManifest {
    /// Engine display version that installed these packs.
    pub engine_version: String,
    /// Source base URL used to download the packs.
    pub source_url: String,
    /// Map of `pack_id -> total_bytes_installed`.
    pub installed_packs: BTreeMap<String, u64>,
}

/// Per-pack inspection state shown in the Project Hub.
#[derive(Debug, Clone)]
pub struct PackCheckState {
    /// Pack identifier.
    pub id: &'static str,
    /// Display title.
    pub name: &'static str,
    /// Short description.
    pub description: &'static str,
    /// Total files in this pack.
    pub total_files: usize,
    /// Number of files currently verified on disk (`len > 0`).
    pub present_files: usize,
    /// Total verified bytes on disk.
    pub bytes_on_disk: u64,
    /// `true` when both the manifest marks this pack installed AND all files exist on disk.
    pub installed: bool,
}

/// Aggregate local installation state for all [`STARTER_PACKS`].
#[derive(Debug, Clone, Default)]
pub struct StarterPacksStatus {
    /// Per-pack status entries matching [`STARTER_PACKS`].
    pub packs: Vec<PackCheckState>,
    /// `true` if `assets/.rustforge_starter_packs.ron` exists and parsed cleanly.
    pub manifest_present: bool,
    /// Total bytes across all verified starter files.
    pub total_bytes: u64,
}

impl StarterPacksStatus {
    /// Inspects `workspace_root` on disk to determine which starter packs are installed.
    #[must_use]
    pub fn scan(workspace_root: &Path) -> Self {
        let manifest_path = workspace_root.join(STARTER_PACKS_MANIFEST);
        let manifest = std::fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|s| ron::from_str::<InstalledPacksManifest>(&s).ok());
        let manifest_present = manifest.is_some();

        let mut packs = Vec::with_capacity(STARTER_PACKS.len());
        let mut total_bytes = 0u64;

        for spec in STARTER_PACKS {
            let mut present_files = 0usize;
            let mut bytes_on_disk = 0u64;
            for rel in spec.files {
                let full = workspace_root.join(rel);
                if let Ok(meta) = std::fs::metadata(&full) {
                    if meta.is_file() && meta.len() > 0 {
                        present_files += 1;
                        bytes_on_disk += meta.len();
                    }
                }
            }
            let listed_in_manifest = manifest
                .as_ref()
                .is_some_and(|m| m.installed_packs.contains_key(spec.id));
            let installed = listed_in_manifest && present_files == spec.files.len();
            total_bytes += bytes_on_disk;

            packs.push(PackCheckState {
                id: spec.id,
                name: spec.name,
                description: spec.description,
                total_files: spec.files.len(),
                present_files,
                bytes_on_disk,
                installed,
            });
        }

        Self {
            packs,
            manifest_present,
            total_bytes,
        }
    }

    /// Returns `true` only when ALL required starter packs are downloaded and verified.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.manifest_present && !self.packs.is_empty() && self.packs.iter().all(|p| p.installed)
    }

    /// Returns the number of fully installed packs.
    #[must_use]
    pub fn installed_pack_count(&self) -> usize {
        self.packs.iter().filter(|p| p.installed).count()
    }
}

/// Real-time progress updates streamed from the background HTTPS download thread.
#[derive(Debug, Clone)]
pub enum DownloadEvent {
    /// Started downloading a specific file `(completed_so_far, total_files, rel_path)`.
    DownloadingFile {
        /// Number of files finished before this one.
        completed_files: usize,
        /// Total files to download across all packs.
        total_files: usize,
        /// Workspace-relative file currently downloading.
        rel_path: String,
    },
    /// Finished downloading a single file with exact byte count.
    FileCompleted {
        /// Number of files completed so far.
        completed_files: usize,
        /// Total files to download.
        total_files: usize,
        /// Workspace-relative file that finished.
        rel_path: String,
        /// Exact bytes written to disk.
        bytes: u64,
    },
    /// All starter packs downloaded cleanly and manifest persisted.
    FinishedOk {
        /// Total files downloaded.
        total_files: usize,
        /// Cumulative bytes downloaded.
        total_bytes: u64,
    },
    /// Network or filesystem error aborted the download.
    Failed {
        /// Human-readable diagnostic error message.
        error: String,
    },
}

/// Live UI-facing progress snapshot for an in-flight starter asset download.
#[derive(Debug, Clone, Default)]
pub struct DownloadProgress {
    /// `true` while the background download thread is active.
    pub in_progress: bool,
    /// Number of files completed so far.
    pub completed_files: usize,
    /// Total files queued in this download run.
    pub total_files: usize,
    /// Total bytes downloaded so far.
    pub bytes_downloaded: u64,
    /// Current file being fetched from GitHub.
    pub current_file: String,
    /// Last error message if the download failed.
    pub last_error: Option<String>,
    /// Last success notice once all packs finish downloading.
    pub last_success: Option<String>,
}

/// Spawns a background thread that downloads all [`STARTER_PACKS`] from `base_url`
/// into `workspace_root`, streaming real [`DownloadEvent`] updates via `mpsc::Receiver`.
#[must_use]
pub fn spawn_starter_packs_download(
    workspace_root: PathBuf,
    base_url: String,
) -> Receiver<DownloadEvent> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let total_files = total_starter_file_count();
        let mut completed_files = 0usize;
        let mut total_bytes = 0u64;
        let mut installed_packs = BTreeMap::new();

        for spec in STARTER_PACKS {
            let mut pack_bytes = 0u64;
            for &rel_path in spec.files {
                let _ = tx.send(DownloadEvent::DownloadingFile {
                    completed_files,
                    total_files,
                    rel_path: rel_path.to_owned(),
                });

                let url = asset_download_url(&base_url, rel_path);
                let dest = workspace_root.join(rel_path);
                match download_url_to_file(&url, &dest) {
                    Ok(bytes) => {
                        completed_files += 1;
                        pack_bytes += bytes;
                        total_bytes += bytes;
                        info!(file = rel_path, bytes, "Downloaded starter asset from GitHub");
                        let _ = tx.send(DownloadEvent::FileCompleted {
                            completed_files,
                            total_files,
                            rel_path: rel_path.to_owned(),
                            bytes,
                        });
                    }
                    Err(err) => {
                        error!(file = rel_path, url = %url, "Starter asset download failed: {err}");
                        let _ = tx.send(DownloadEvent::Failed { error: err });
                        return;
                    }
                }
            }
            installed_packs.insert(spec.id.to_owned(), pack_bytes);
        }

        let manifest = InstalledPacksManifest {
            engine_version: crate::ui::theme::DISPLAY_VERSION.to_owned(),
            source_url: base_url,
            installed_packs,
        };
        let manifest_path = workspace_root.join(STARTER_PACKS_MANIFEST);
        if let Some(parent) = manifest_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let pretty = ron::ser::PrettyConfig::new().depth_limit(4);
        match ron::ser::to_string_pretty(&manifest, pretty)
            .map_err(|e| format!("Failed to serialize starter pack manifest: {e}"))
            .and_then(|ron_str| {
                std::fs::write(&manifest_path, ron_str)
                    .map_err(|e| format!("Failed to write '{}': {e}", manifest_path.display()))
            }) {
            Ok(()) => {
                info!(
                    total_files,
                    total_bytes,
                    "All RustForge starter asset packs downloaded and verified"
                );
                let _ = tx.send(DownloadEvent::FinishedOk {
                    total_files,
                    total_bytes,
                });
            }
            Err(err) => {
                error!("{err}");
                let _ = tx.send(DownloadEvent::Failed { error: err });
            }
        }
    });
    rx
}

/// Removes the local starter-pack installation manifest so the user can test or trigger
/// a fresh online download cleanly.
pub fn reset_starter_packs_manifest(workspace_root: &Path) -> Result<(), String> {
    let manifest_path = workspace_root.join(STARTER_PACKS_MANIFEST);
    if manifest_path.exists() {
        std::fs::remove_file(&manifest_path)
            .map_err(|e| format!("Failed to remove '{}': {e}", manifest_path.display()))?;
    }
    Ok(())
}

/// Downloads `url` to `dest_path` atomically (via `.part` temp file) using the OS `curl` binary.
///
/// # Errors
///
/// Returns a descriptive error string if the network request fails, returns an HTTP error
/// status (`>= 400`), or produces an empty file.
pub fn download_url_to_file(url: &str, dest_path: &Path) -> Result<u64, String> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Could not create directory '{}': {e}",
                parent.display()
            )
        })?;
    }

    let tmp_path = dest_path.with_extension("download.part");
    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };

    let mut cmd = Command::new(curl_bin);
    cmd.args([
        "-f",
        "-s",
        "-S",
        "-L",
        "--connect-timeout",
        "12",
        "--max-time",
        "45",
        "--retry",
        "1",
        "-o",
    ])
    .arg(&tmp_path)
    .arg(url);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().map_err(|e| {
        format!("Failed to launch `{curl_bin}` for online download: {e}")
    })?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_path);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let detail = if stderr.is_empty() {
            format!("exit code {:?}", output.status.code())
        } else {
            stderr
        };
        return Err(format!("Download failed for '{url}': {detail}"));
    }

    let bytes = std::fs::metadata(&tmp_path)
        .map(|m| m.len())
        .unwrap_or(0);
    if bytes == 0 {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Downloaded file from '{url}' was empty (0 bytes)"));
    }

    if dest_path.exists() {
        let _ = std::fs::remove_file(dest_path);
    }
    std::fs::rename(&tmp_path, dest_path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("Failed to move downloaded file to '{}': {e}", dest_path.display())
    })?;

    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_clean_github_raw_urls() {
        assert_eq!(
            asset_download_url(OFFICIAL_ASSETS_BASE_URL, "assets/models/pyramid.glb"),
            "https://raw.githubusercontent.com/vannnemcee/RustForge/main/assets/models/pyramid.glb"
        );
        assert_eq!(
            asset_download_url("https://example.com/", r"assets\audio\jump.wav"),
            "https://example.com/assets/audio/jump.wav"
        );
    }

    #[test]
    fn scan_reports_not_ready_when_manifest_or_files_missing_and_ready_when_complete() {
        let temp = std::env::temp_dir().join("rustforge_starter_packs_test");
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).expect("create temp");

        // Fresh workspace without manifest is NOT ready
        let status_empty = StarterPacksStatus::scan(&temp);
        assert!(!status_empty.is_ready());
        assert_eq!(status_empty.installed_pack_count(), 0);

        // Create all expected files + valid manifest
        let mut installed_packs = BTreeMap::new();
        for spec in STARTER_PACKS {
            for rel in spec.files {
                let p = temp.join(rel);
                std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
                std::fs::write(&p, b"TEST_ASSET_PAYLOAD").expect("write");
            }
            installed_packs.insert(spec.id.to_owned(), 18);
        }
        let manifest = InstalledPacksManifest {
            engine_version: "v1.1.0 Alpha".to_owned(),
            source_url: OFFICIAL_ASSETS_BASE_URL.to_owned(),
            installed_packs,
        };
        let manifest_path = temp.join(STARTER_PACKS_MANIFEST);
        std::fs::write(
            &manifest_path,
            ron::ser::to_string_pretty(&manifest, ron::ser::PrettyConfig::new()).expect("ron"),
        )
        .expect("write manifest");

        let status_ready = StarterPacksStatus::scan(&temp);
        assert!(status_ready.is_ready());
        assert_eq!(status_ready.installed_pack_count(), STARTER_PACKS.len());

        // Resetting manifest immediately marks it not ready again
        reset_starter_packs_manifest(&temp).expect("reset");
        let status_reset = StarterPacksStatus::scan(&temp);
        assert!(!status_reset.is_ready());

        let _ = std::fs::remove_dir_all(&temp);
    }
}
