//! Binary entry point for the `rustforge` desktop application.

use std::process::ExitCode;

use rustforge_core::EngineInfo;
use rustforge_editor::cli::help_text;
use rustforge_editor::{CliAction, EditorApp, parse_args};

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
