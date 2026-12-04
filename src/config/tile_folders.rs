use laravel::config::Section;
use serde::Serialize;

/// Folders of PMTiles archives that the server reads in place, a desktop
/// feature. The desktop app turns it on and names its watched folder,
/// `~/Library/Application Support/Terra/Tiles`. Users can add more folders.
///
/// Off by default: on a hosted server, a folder path would name a directory
/// on the server, not on the user's computer.
#[derive(Clone, Debug, Section, Serialize)]
pub struct TileFolders {
    #[env("TILE_FOLDERS_ENABLED", default = false)]
    pub enabled: bool,

    /// The watched folder, scanned every time the map opens.
    #[env("TILE_FOLDER")]
    pub default_folder: Option<String>,
}
