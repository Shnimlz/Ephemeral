mod catalog;

use std::ffi::OsStr;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "Ephemeral — herramientas para el runtime\n\nUso:\n  ephemeral catalog inspect <directorio>\n  ephemeral catalog verify <directorio>";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        [command, action, root] if command == "catalog" => {
            let verify_files = match action.to_str() {
                Some("inspect") => false,
                Some("verify") => true,
                _ => return usage_error(),
            };
            match catalog::inspect(Path::new(root), verify_files) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [arg] if arg == OsStr::new("--version") => {
            println!("ephemeral {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => usage_error(),
    }
}

fn usage_error() -> ExitCode {
    eprintln!("{HELP}");
    ExitCode::from(2)
}
