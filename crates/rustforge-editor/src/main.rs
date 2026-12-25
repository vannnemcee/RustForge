//! Binary entry point for the `rustforge` desktop application.

use std::process::ExitCode;

use rustforge_core::{EngineInfo, LogLevel, init_logging};
use rustforge_editor::cli::help_text;
use rustforge_editor::{CliAction, EditorApp, parse_args};
use rustforge_project::{ExportOptions, ExportPipeline, ProjectManager};

fn main() -> ExitCode {
    let args = std::env::args().skip(1);

    match parse_args(args) {
        Ok(CliAction::ShowHelp) => {
            print!("{}", help_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::ShowVersion) => {
            println!("{}", EngineInfo::current());
            ExitCode::SUCCESS
        }
        Ok(CliAction::ExportProject(project_dir)) => {
            let _ = init_logging(LogLevel::Info);
            let project = match ProjectManager::open_project(&project_dir) {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("RustForge export error: could not open '{}': {err}", project_dir.display());
                    return ExitCode::FAILURE;
                }
            };
            let report = ExportPipeline::export_project(&project, &ExportOptions::default());
            for entry in &report.logs {
                println!("[{}] {}", entry.level.tag(), entry.message);
            }
            if report.success {
                ExitCode::SUCCESS
            } else {
                eprintln!(
                    "RustForge export failed: {}",
                    report.error.as_deref().unwrap_or("unknown error")
                );
                ExitCode::FAILURE
            }
        }
        Ok(CliAction::Run(options)) => match EditorApp::new(options).and_then(|app| app.run()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("RustForge startup error: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("RustForge argument error: {err}");
            ExitCode::FAILURE
        }
    }
}
