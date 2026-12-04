//! Folders of PMTiles archives read in place (a desktop feature). The
//! watched folder comes from `TILE_FOLDER`; users can add more. With
//! `TILE_FOLDERS_ENABLED` off, as on a hosted server, every route here
//! answers `404`.

use std::path::{Path, PathBuf};

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::config::filesystems::LocalDisk;
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::task;
use laravel::validation::invalid;
use serde::Serialize;

use crate::config::tile_folders::TileFolders;
use crate::models::{TileFolder, User};
use crate::tiles::{self, FolderArchive, FolderScan};

/// The most folders one user can add.
pub const MAX_FOLDERS: usize = 20;

/// A folder and what's in it, as the map page shows it.
#[derive(Clone, Debug, Serialize)]
pub struct Folder {
    /// The added folder's id; `None` for the watched folder.
    pub id: Option<i64>,
    pub path: String,
    pub name: String,
    pub watched: bool,
    #[serde(flatten)]
    pub scan: FolderScan,
}

/// The folders this user's map reads from: the watched folder, then the
/// ones they added, oldest first.
async fn folders(user: &User, config: &TileFolders) -> laravel::Result<Vec<(Option<i64>, String)>> {
    let mut folders = Vec::new();
    if let Some(path) = config.default_folder.as_deref().filter(|p| !p.is_empty()) {
        folders.push((None, path.to_owned()));
    }

    let added = TileFolder::query()
        .filter(TileFolder::user_id.eq(user.id))
        .order_by(TileFolder::id.asc())
        .get()
        .await?;
    folders.extend(
        added
            .into_iter()
            .map(|folder| (Some(folder.id), folder.path)),
    );

    Ok(folders)
}

/// Scan every folder this user's map reads from. Off the async threads,
/// since a folder can be large or on a slow drive.
pub async fn scan_all(user: &User, config: &TileFolders) -> laravel::Result<Vec<Folder>> {
    if !config.enabled {
        return Ok(Vec::new());
    }

    let folders = folders(user, config).await?;
    let scanned = task::spawn_blocking(move || {
        folders
            .into_iter()
            .map(|(id, path)| {
                let scan = tiles::scan(Path::new(&path));
                Folder {
                    id,
                    name: display_name(&path),
                    watched: id.is_none(),
                    path,
                    scan,
                }
            })
            .collect::<Vec<_>>()
    })
    .await?;

    Ok(scanned)
}

/// Every archive in the scanned folders, for the basemap selector. An
/// archive in two folders is listed once.
pub fn archives(folders: &[Folder]) -> Vec<FolderArchive> {
    let mut archives: Vec<FolderArchive> = Vec::new();
    for folder in folders {
        for archive in &folder.scan.archives {
            if !archives.iter().any(|a| a.id == archive.id) {
                archives.push(archive.clone());
            }
        }
    }
    archives
}

/// Whether `id` is an archive in one of this user's folders.
async fn owns(
    user: &User,
    config: &TileFolders,
    id: &str,
) -> laravel::Result<Option<tiles::Located>> {
    if !config.enabled {
        return Ok(None);
    }

    // A scan fills the index; after a restart, the first request scans.
    if tiles::locate(id).is_none() {
        scan_all(user, config).await?;
    }
    let Some(located) = tiles::locate(id) else {
        return Ok(None);
    };

    let allowed = folders(user, config).await?;
    let allowed = allowed
        .iter()
        .any(|(_, path)| tiles::resolve(Path::new(path)) == located.folder);

    Ok(allowed.then_some(located))
}

/// Whether `tiles:<id>` names an archive this user can select.
pub async fn can_select(user: &User, config: &TileFolders, source: &str) -> laravel::Result<bool> {
    match source.strip_prefix("tiles:") {
        Some(id) => Ok(owns(user, config, id).await?.is_some()),
        None => Ok(false),
    }
}

/// Serve an archive from a folder with HTTP range support. Unknown ids, and
/// archives in folders this user didn't add, are a `404`.
pub async fn file(
    user: Authenticated<User>,
    config: Section<TileFolders>,
    Params(id): Params<String>,
) -> laravel::Result<FileResponse> {
    let Some(located) = owns(&user, &config, &id).await? else {
        laravel::abort!(404);
    };

    Ok(
        storage::build(LocalDisk::new(located.dir.to_string_lossy().into_owned()))?
            .response(&located.file_name)?
            .content_type("application/vnd.pmtiles"),
    )
}

#[laravel::input]
#[validate(authenticated)]
pub struct AddFolder {
    #[validate(required, max_length(4096))]
    path: String,
}

/// Add a folder for the map to read archives from.
pub async fn add(
    user: Authenticated<User>,
    config: Section<TileFolders>,
    Valid(form): Valid<AddFolder>,
) -> laravel::Result<Redirect> {
    if !config.enabled {
        laravel::abort!(404);
    }

    let path = expand_home(form.path.trim());
    if !path.is_absolute() {
        invalid!(path => if cfg!(windows) {
            r"Enter the folder's full path, such as D:\Maps or ~\Maps."
        } else {
            "Enter the folder's full path, starting with / or ~/."
        });
    }
    if !path.is_dir() {
        invalid!(path => format!("There's no folder at {}.", path.display()));
    }

    let resolved = tiles::resolve(&path);
    let existing = folders(&user, &config).await?;
    if existing.len() >= MAX_FOLDERS + usize::from(config.default_folder.is_some()) {
        invalid!(path => format!("You can add up to {MAX_FOLDERS} folders. Remove one first."));
    }
    if existing
        .iter()
        .any(|(_, other)| tiles::resolve(Path::new(other)) == resolved)
    {
        invalid!(path => "That folder is already on the list.");
    }

    let path = resolved.to_string_lossy().into_owned();
    create!(TileFolder {
        user_id: user.id,
        path: path.clone(),
    })
    .await?;

    let scan = {
        let path = path.clone();
        task::spawn_blocking(move || tiles::scan(Path::new(&path))).await?
    };
    let found = match scan.archives.len() {
        0 => "no PMTiles archives yet".to_owned(),
        1 => "1 PMTiles archive".to_owned(),
        n => format!("{n} PMTiles archives"),
    };

    Ok(Redirect::to("/map").with("status", format!("Added {}: {found}.", display_name(&path))))
}

/// Stop reading archives from a folder. Its files aren't touched.
pub async fn remove(
    user: Authenticated<User>,
    config: Section<TileFolders>,
    Params(id): Params<i64>,
) -> laravel::Result<Redirect> {
    if !config.enabled {
        laravel::abort!(404);
    }

    let folder = TileFolder::query()
        .filter(TileFolder::id.eq(id))
        .filter(TileFolder::user_id.eq(user.id))
        .first_or_fail()
        .await?;
    let name = display_name(&folder.path);
    folder.delete().await?;

    Ok(Redirect::to("/map").with(
        "status",
        format!("Removed {name} from the list. Its files weren't changed."),
    ))
}

/// `~/Maps` → `/Users/you/Maps`. On Windows, where the home folder is
/// `USERPROFILE`, `~\Maps` → `C:\Users\you\Maps` too.
fn expand_home(path: &str) -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix(r"~\"));

    match (rest, home) {
        (Some(rest), Some(home)) => home.join(rest),
        (None, Some(home)) if path == "~" => home,
        _ => PathBuf::from(path),
    }
}

/// What the map page calls the system file manager.
pub fn file_manager() -> &'static str {
    if cfg!(target_os = "macos") {
        "Finder"
    } else if cfg!(windows) {
        "Explorer"
    } else {
        "the file manager"
    }
}

/// An example path for the add-folder field.
pub fn folder_example() -> &'static str {
    if cfg!(windows) {
        r"D:\Maps or ~\Maps"
    } else {
        "~/Maps or /Volumes/Tiles"
    }
}

fn display_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}
