//! Explicit local file operations. Protocol commands have no access here.

use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
};

use halcyon::core::app::UiWakeHandle;
use halcyon_wireframe::{Design, LIMITS};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Template {
    Blank,
    Settings,
    Dashboard,
}

impl Template {
    pub fn design(self) -> Result<Design, String> {
        let bytes = match self {
            Self::Blank => include_bytes!("../designs/blank.json").as_slice(),
            Self::Settings => include_bytes!("../designs/settings.json").as_slice(),
            Self::Dashboard => include_bytes!("../designs/dashboard.json").as_slice(),
        };
        Design::from_json(bytes).map_err(|error| error.to_string())
    }
}

pub(crate) fn load(path: &Path) -> Result<Design, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LIMITS.design_bytes as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("{} · {error}", path.display()))?;

    Design::from_json(&bytes).map_err(|error| format!("{} · {error}", path.display()))
}

pub(crate) fn save_copy(path: PathBuf, design: Design, wake: UiWakeHandle) -> Result<Receiver<Result<PathBuf, String>>, String> {
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("wireframe-save".into())
        .spawn(move || {
            let result = write_copy(&path, &design).map(|()| path);
            if send.send(result).is_ok() {
                if let Err(error) = wake.wake() {
                    eprintln!("Wireframe save notification: {error}");
                }
            }
        })
        .map_err(|error| error.to_string())?;

    Ok(receive)
}

fn write_copy(path: &Path, design: &Design) -> Result<(), String> {
    let bytes = serde_json::to_vec(design).map_err(|error| error.to_string())?;
    // create_new admits only an unoccupied path. No replacement is implicit.
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("Could not create {} · {error}", path.display()))?;
    output
        .write_all(&bytes)
        .and_then(|()| output.sync_all())
        .map_err(|error| format!("Could not finish {} · {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_creates_a_loadable_copy_and_refuses_an_existing_file() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&workspace).unwrap();
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = workspace.join(format!("wireframe-save-{}-{id}.json", std::process::id()));
        let design = Template::Settings.design().unwrap();
        write_copy(&path, &design).unwrap();
        assert_eq!(load(&path).unwrap(), design);
        assert!(write_copy(&path, &Design::blank()).is_err());
        assert_eq!(load(&path).unwrap(), design);
    }
}
