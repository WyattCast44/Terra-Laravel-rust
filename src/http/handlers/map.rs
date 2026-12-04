use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::config::map::MapConfig;
use crate::config::tile_folders::TileFolders;
use crate::http::handlers::{archives, tile_folders};
use crate::models::{MapArchive, User};

/// Signed-in users go to the map, everyone else to the sign-in form.
pub async fn home(auth: Auth<User>) -> laravel::Result<Redirect> {
    if auth.check().await? {
        Ok(Redirect::to("/map"))
    } else {
        Ok(Redirect::to("/login"))
    }
}

/// A PMTiles archive the map page can show: the saved one, or one in a
/// folder. Tiles are read from `url` with HTTP range requests.
#[derive(Serialize)]
struct PmtilesSource {
    source: String,
    url: String,
    vector: bool,
    bounds: [f64; 4],
}

/// The protected MapLibre page, opened on the source the user last chose.
#[laravel::auth::page(home)]
pub async fn show(
    user: Authenticated<User>,
    map: Section<MapConfig>,
    folders_config: Section<TileFolders>,
) -> laravel::Result<View> {
    let archive = match user.selected_archive_id {
        Some(id) => {
            MapArchive::query()
                .filter(MapArchive::id.eq(id))
                .filter(MapArchive::user_id.eq(user.id))
                .first()
                .await?
        }
        None => None,
    };

    // Scanning the folders here is what makes new archives appear: drop a
    // file in the Tiles folder, open or reload the map, and it's listed.
    let folders = tile_folders::scan_all(&user, &folders_config).await?;
    let folder_archives = tile_folders::archives(&folders);

    let source = if archive.is_some() && user.map_source == "archive" {
        "archive".to_owned()
    } else if folder_archives.iter().any(|a| a.source == user.map_source) {
        user.map_source.clone()
    } else {
        "online".to_owned()
    };

    // Every PMTiles source the map can show, for the page's script.
    let mut pmtiles = Vec::new();
    if let Some(archive) = &archive {
        pmtiles.push(PmtilesSource {
            source: "archive".to_owned(),
            url: format!("/archives/{}/file", archive.id),
            vector: archive.tile_type == "mvt",
            bounds: [archive.west, archive.south, archive.east, archive.north],
        });
    }
    pmtiles.extend(folder_archives.iter().map(|archive| PmtilesSource {
        source: archive.source.clone(),
        url: format!("/tiles/{}/file", archive.id),
        vector: archive.vector,
        bounds: archive.bounds,
    }));

    Ok(view(
        "map",
        data! {
            user => &*user,
            map => &*map,
            archive,
            source,
            pmtiles,
            max_upload_bytes => archives::MAX_MEGABYTES * 1024 * 1024,
            tile_folders_enabled => folders_config.enabled,
            file_manager => tile_folders::file_manager(),
            folder_example => tile_folders::folder_example(),
            folders,
            folder_archives,
        },
    ))
}
