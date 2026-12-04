//! The two native actions the map page may ask for: choosing a folder of
//! PMTiles archives, and showing a folder in Finder. The page then tells the
//! server about the folder; the server does the reading.

use std::path::{Path, PathBuf};

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Open the native folder picker. Returns the chosen folder's path, or
/// `None` if the user cancelled.
#[tauri::command]
pub async fn pick_tile_folder(app: AppHandle) -> Option<String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Add a folder of PMTiles archives");
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        dialog = dialog.set_directory(PathBuf::from(home));
    }

    // This command is async, so it runs off the main thread, where a
    // blocking dialog is allowed.
    dialog
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
        .map(|path| path.display().to_string())
}

/// Show a folder in Finder. Only existing folders: this can't open files or
/// launch apps.
#[tauri::command]
pub fn show_folder(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.is_dir() {
        return Err("That isn't a folder.".to_owned());
    }

    reveal(&path).map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn reveal(path: &Path) -> std::io::Result<()> {
    // A folder with an extension may be a package such as an app, which
    // `open` would launch. Select those in their parent folder instead.
    let mut command = std::process::Command::new("open");
    if path.extension().is_some() {
        command.arg("-R");
    }
    command.arg(path).spawn().map(|_| ())
}

#[cfg(not(target_os = "macos"))]
fn reveal(path: &Path) -> std::io::Result<()> {
    let opener = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(path)
        .spawn()
        .map(|_| ())
}
