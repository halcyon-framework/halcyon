//! The native Wireframe workspace and its opt-in local process interface.

mod editor;
mod storage;
mod transport;

use std::{cell::Cell, ffi::OsString, path::PathBuf, process::ExitCode, rc::Rc};

use halcyon::prelude::{App, AppConfig};
use halcyon_wireframe::Design;

use editor::Editor;
use storage::{Template, load};

enum Launch {
    Check(PathBuf),
    Edit { path: Option<PathBuf>, stdio: bool },
}

fn arguments(args: impl IntoIterator<Item = OsString>) -> Result<Option<Launch>, String> {
    let mut args = args.into_iter();
    let mut check = None;
    let mut load = None;
    let mut stdio = false;

    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--check") if check.is_none() => check = Some(PathBuf::from(args.next().ok_or("--check requires a path")?)),
            Some("--load") if load.is_none() => load = Some(PathBuf::from(args.next().ok_or("--load requires a path")?)),
            Some("--stdio") if !stdio => stdio = true,
            Some("--help" | "-h") if !stdio && check.is_none() && load.is_none() && args.next().is_none() => return Ok(None),
            _ => return Err(format!("unknown or repeated argument {flag:?}")),
        }
    }

    if let Some(path) = check {
        if load.is_some() || stdio {
            return Err("--check is a separate invocation".into());
        }
        Ok(Some(Launch::Check(path)))
    } else {
        Ok(Some(Launch::Edit { path: load, stdio }))
    }
}

fn run() -> Result<(), String> {
    match arguments(std::env::args_os().skip(1))? {
        None => println!("Usage: wireframe [--load PATH] [--stdio]\n       wireframe --check PATH"),
        Some(Launch::Check(path)) => {
            let design = load(&path)?;
            println!("Valid design v{} with {} entries", design.version, design.hierarchy().len());
        }
        Some(Launch::Edit { path, stdio }) => {
            let design: Design = match path {
                Some(path) => load(&path)?,
                None => Template::Settings.design()?,
            };
            let refused = Rc::new(Cell::new(false));
            let report = refused.clone();
            App::new(AppConfig::new("Halcyon Wireframe").with_size(1280.0, 800.0)).run_with_startup_error_handler(Editor::new(design, stdio), move |error| {
                report.set(true);
                eprintln!("Wireframe startup refused: {error}");
            });
            if refused.get() {
                return Err("could not start the native editor".into());
            }
        }
    }

    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Wireframe: {error}");
            ExitCode::FAILURE
        }
    }
}
