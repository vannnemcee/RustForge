//! Non-blocking native OS File Explorer dialogs (zero external crates, zero `unsafe`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Launches the native OS "Choose File" dialog on a background thread and returns a
/// non-blocking [`Receiver`] that yields `Some(PathBuf)` when a file is chosen or `None` if cancelled.
#[must_use]
pub fn spawn_asset_file_picker() -> Receiver<Option<PathBuf>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let picked = pick_asset_file_blocking();
        let _ = tx.send(picked);
    });
    rx
}

/// Opens `dir` in the native OS file manager (Windows Explorer on Windows).
pub fn open_directory_in_file_manager(dir: &Path) {
    #[cfg(target_os = "windows")]
    {
        let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let cleaned = canonical
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let _ = Command::new("explorer.exe").arg(cleaned).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(dir).spawn();
    }
}

fn pick_asset_file_blocking() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        // Uses .NET System.Windows.Forms.OpenFileDialog via hidden STA PowerShell
        // so the genuine Windows File Explorer picker opens with zero console window flash.
        let ps_script = concat!(
            "Add-Type -AssemblyName System.Windows.Forms; ",
            "$d = New-Object System.Windows.Forms.OpenFileDialog; ",
            "$d.Title = 'Import Asset into RustForge Engine'; ",
            "$d.Filter = 'All RustForge Assets (*.png;*.jpg;*.jpeg;*.glb;*.gltf;*.wav;*.ogg;*.mp3;*.flac;*.ron;*.wgsl)|*.png;*.jpg;*.jpeg;*.glb;*.gltf;*.wav;*.ogg;*.mp3;*.flac;*.ron;*.wgsl|",
            "3D Models (*.glb;*.gltf)|*.glb;*.gltf|",
            "Images & Sprites (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg|",
            "Audio (*.wav;*.ogg;*.mp3;*.flac)|*.wav;*.ogg;*.mp3;*.flac|",
            "Scenes & Shaders (*.ron;*.json;*.wgsl)|*.ron;*.json;*.wgsl|",
            "All Files (*.*)|*.*'; ",
            "$d.RestoreDirectory = $true; ",
            "if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { ",
            "  [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
            "  Write-Output $d.FileName ",
            "}"
        );
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-STA",
                "-WindowStyle",
                "Hidden",
                "-Command",
                ps_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let output = Command::new("zenity")
            .args(["--file-selection", "--title=Import Asset into RustForge"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }
}
