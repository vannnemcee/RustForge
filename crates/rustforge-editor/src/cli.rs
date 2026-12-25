//! Command-line argument parsing for the `rustforge` desktop binary.

use std::path::PathBuf;

use rustforge_core::{EngineConfig, EngineInfo, LogLevel, WorkspaceMode};

use crate::app::EditorError;

/// Runtime options parsed from CLI arguments.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchOptions {
    /// Core engine startup configuration.
    pub config: EngineConfig,
    /// Optional frame limit after which the window closes cleanly (useful for automated
    /// smoke tests and profiling). `None` keeps the window open until the user closes it.
    pub max_frames: Option<u64>,
    /// Optional explicit UI zoom/DPI scale factor override (e.g., `1.25` for 125%, `1.5` for 150%).
    pub ui_scale_override: Option<f32>,
}

/// Action resolved from command-line arguments.
#[derive(Debug, Clone, PartialEq)]
pub enum CliAction {
    /// Launch the RustForge application with the parsed options.
    Run(LaunchOptions),
    /// Export the RustForge project at the specified directory into a standalone executable bundle.
    ExportProject(PathBuf),
    /// Print CLI usage instructions and exit cleanly.
    ShowHelp,
    /// Print engine version metadata and exit cleanly.
    ShowVersion,
}

/// Formats CLI usage text for `--help`.
#[must_use]
pub fn help_text() -> String {
    let info = EngineInfo::current();
    format!(
        "{info}\n\n\
USAGE:\n    rustforge [OPTIONS]\n\n\
OPTIONS:\n    \
    -h, --help                 Show this help message and exit\n    \
    -V, --version              Show engine version information and exit\n    \
    --log-level <LEVEL>        Set log verbosity (error, warn, info, debug, trace)\n    \
    --mode <2d|3d>             Set initial workspace mode (default: 3d)\n    \
    --width <PX>               Override initial window width in logical pixels\n    \
    --height <PX>              Override initial window height in logical pixels\n    \
    --scale <FACTOR>           Override UI scale factor (e.g. 1.0, 1.25, 1.5)\n    \
    --max-frames <COUNT>       Exit cleanly after rendering COUNT frames\n    \
    --export <PROJECT_DIR>     Export project to standalone executable bundle and exit\n\n\
WINDOW CONTROLS (Milestone 8):\n    \
    F2                         Switch between 3D Workspace and 2D Workspace\n    \
    F5 / F9                    Save / Load active scene (projects/default_scene.ron)\n    \
    Space                      Bounce 3D Physics Sphere (3D) / Jump 2D Slime (2D)\n    \
    B / L                      Toggle 3D Skybox (3D) / Toggle 2D Lighting (2D)\n    \
    Right-Drag / Arrows / Q,E  Orbit 3D camera (in 3D Workspace)\n    \
    WASD                       Pan camera (2D XY / 3D ground XZ)\n    \
    Mouse Wheel / = / -        Zoom camera in / out\n    \
    O / P                      Toggle 3D Perspective/Ortho (3D) / 2D Pixel-Perfect (2D)\n    \
    R                          Reset active camera and respawn physics body\n    \
    Esc                        Close window and exit cleanly\n\n\
ENVIRONMENT:\n    \
    RUST_LOG                   Overrides --log-level with tracing filter directives\n"
    )
}

/// Parses CLI arguments (excluding the program executable name at index 0).
///
/// # Errors
///
/// Returns [`EditorError`] when an unknown flag is provided, a flag value is missing,
/// or a value fails validation.
pub fn parse_args<I, S>(args: I) -> Result<CliAction, EditorError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut options = LaunchOptions::default();
    let mut iter = args.into_iter();

    while let Some(raw_arg) = iter.next() {
        let arg = raw_arg.as_ref();
        match arg {
            "-h" | "--help" => return Ok(CliAction::ShowHelp),
            "-V" | "--version" => return Ok(CliAction::ShowVersion),
            "--export" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--export".to_owned()))?;
                return Ok(CliAction::ExportProject(PathBuf::from(value.as_ref())));
            }
            "--log-level" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--log-level".to_owned()))?;
                options.config.log_level = value.as_ref().parse::<LogLevel>()?;
            }
            "--mode" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--mode".to_owned()))?;
                options.config.default_workspace = value.as_ref().parse::<WorkspaceMode>()?;
            }
            "--width" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--width".to_owned()))?;
                options.config.window_width = parse_u32_flag("--width", value.as_ref())?;
            }
            "--height" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--height".to_owned()))?;
                options.config.window_height = parse_u32_flag("--height", value.as_ref())?;
            }
            "--scale" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--scale".to_owned()))?;
                options.ui_scale_override = Some(parse_scale_flag(value.as_ref())?);
            }
            "--max-frames" => {
                let value = iter
                    .next()
                    .ok_or_else(|| EditorError::MissingFlagValue("--max-frames".to_owned()))?;
                options.max_frames = Some(parse_max_frames(value.as_ref())?);
            }
            _ => {
                if let Some(level) = arg.strip_prefix("--log-level=") {
                    options.config.log_level = level.parse::<LogLevel>()?;
                } else if let Some(mode) = arg.strip_prefix("--mode=") {
                    options.config.default_workspace = mode.parse::<WorkspaceMode>()?;
                } else if let Some(frames) = arg.strip_prefix("--max-frames=") {
                    options.max_frames = Some(parse_max_frames(frames)?);
                } else {
                    return Err(EditorError::UnknownArgument(arg.to_owned()));
                }
            }
        }
    }

    options.config.validate()?;
    Ok(CliAction::Run(options))
}

fn parse_max_frames(raw: &str) -> Result<u64, EditorError> {
    let parsed = raw
        .trim()
        .parse::<u64>()
        .map_err(|_| EditorError::InvalidFlagValue {
            flag: "--max-frames".to_owned(),
            value: raw.to_owned(),
        })?;
    if parsed == 0 {
        return Err(EditorError::InvalidFlagValue {
            flag: "--max-frames".to_owned(),
            value: raw.to_owned(),
        });
    }
    Ok(parsed)
}

fn parse_u32_flag(flag: &str, raw: &str) -> Result<u32, EditorError> {
    let parsed = raw
        .trim()
        .parse::<u32>()
        .map_err(|_| EditorError::InvalidFlagValue {
            flag: flag.to_owned(),
            value: raw.to_owned(),
        })?;
    if parsed == 0 {
        return Err(EditorError::InvalidFlagValue {
            flag: flag.to_owned(),
            value: raw.to_owned(),
        });
    }
    Ok(parsed)
}

fn parse_scale_flag(raw: &str) -> Result<f32, EditorError> {
    let parsed = raw
        .trim()
        .parse::<f32>()
        .map_err(|_| EditorError::InvalidFlagValue {
            flag: "--scale".to_owned(),
            value: raw.to_owned(),
        })?;
    if !parsed.is_finite() || !(0.5..=4.0).contains(&parsed) {
        return Err(EditorError::InvalidFlagValue {
            flag: "--scale".to_owned(),
            value: raw.to_owned(),
        });
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_args_as_default_run() {
        let action = parse_args(Vec::<&str>::new());
        assert_eq!(action, Ok(CliAction::Run(LaunchOptions::default())));
    }

    #[test]
    fn parses_help_and_version_flags() {
        assert_eq!(parse_args(["--help"]), Ok(CliAction::ShowHelp));
        assert_eq!(parse_args(["-h"]), Ok(CliAction::ShowHelp));
        assert_eq!(parse_args(["--version"]), Ok(CliAction::ShowVersion));
        assert_eq!(parse_args(["-V"]), Ok(CliAction::ShowVersion));
    }

    #[test]
    fn parses_log_level_workspace_mode_and_max_frames() {
        let action = parse_args(["--log-level", "debug", "--mode=2d", "--max-frames", "5"])
            .expect("valid cli args");
        match action {
            CliAction::Run(options) => {
                assert_eq!(options.config.log_level, LogLevel::Debug);
                assert_eq!(options.config.default_workspace, WorkspaceMode::Mode2D);
                assert_eq!(options.max_frames, Some(5));
            }
            other => panic!("expected Run action, got {other:?}"),
        }
    }

    #[test]
    fn rejects_invalid_max_frames() {
        assert_eq!(
            parse_args(["--max-frames=0"]),
            Err(EditorError::InvalidFlagValue {
                flag: "--max-frames".to_owned(),
                value: "0".to_owned(),
            })
        );
        assert_eq!(
            parse_args(["--max-frames", "abc"]),
            Err(EditorError::InvalidFlagValue {
                flag: "--max-frames".to_owned(),
                value: "abc".to_owned(),
            })
        );
    }

    #[test]
    fn rejects_missing_flag_value() {
        assert_eq!(
            parse_args(["--log-level"]),
            Err(EditorError::MissingFlagValue("--log-level".to_owned()))
        );
        assert_eq!(
            parse_args(["--mode"]),
            Err(EditorError::MissingFlagValue("--mode".to_owned()))
        );
        assert_eq!(
            parse_args(["--max-frames"]),
            Err(EditorError::MissingFlagValue("--max-frames".to_owned()))
        );
    }

    #[test]
    fn rejects_unknown_argument() {
        assert_eq!(
            parse_args(["--nonexistent"]),
            Err(EditorError::UnknownArgument("--nonexistent".to_owned()))
        );
    }
}
