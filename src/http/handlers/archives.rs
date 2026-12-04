use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::validation::invalid;

use laravel::config::Section;

use crate::config::tile_folders::TileFolders;
use crate::http::handlers::tile_folders;
use crate::models::{MapArchive, User};
use crate::pmtiles;

/// The disk that holds imported archives (see `src/config/filesystems.rs`).
pub const DISK: &str = "archives";

/// The largest archive the import accepts. The route's upload limit matches.
pub const MAX_MEGABYTES: usize = 512;

#[laravel::input]
#[validate(authenticated)]
pub struct ImportArchive {
    #[validate(required, file, max_kilobytes(524_288))]
    archive: UploadedFile,
}

/// Import a PMTiles archive and select it.
///
/// The header is checked before anything is stored, so an invalid file
/// leaves the current archive and selection exactly as they were. A valid
/// one replaces the user's previous archive: the proof of concept keeps one
/// archive per user.
pub async fn import(
    user: Authenticated<User>,
    Valid(form): Valid<ImportArchive>,
) -> laravel::Result<Redirect> {
    let file = &form.archive;

    let header = match pmtiles::read(file.path())? {
        Ok(header) => header,
        Err(reason) => invalid!(archive => reason.to_string()),
    };

    let previous = MapArchive::first_where(MapArchive::user_id.eq(user.id)).await?;

    let path = file
        .store_as(
            user.id.to_string(),
            format!("{}.pmtiles", laravel::str::random(32).to_lowercase()),
        )
        .disk(DISK)
        .await?;

    let name: String = file.client_name().chars().take(200).collect();
    let [west, south, east, north] = header.bounds;
    let (center_lon, center_lat, center_zoom) = header.center;

    let archive = create!(MapArchive {
        user_id: user.id,
        name: if name.trim().is_empty() {
            "archive.pmtiles".to_owned()
        } else {
            name
        },
        path: path.clone(),
        size: i64::try_from(file.size()).unwrap_or(i64::MAX),
        tile_type: header.tile_type.as_str(),
        min_zoom: i16::from(header.min_zoom),
        max_zoom: i16::from(header.max_zoom),
        west,
        south,
        east,
        north,
        center_lon,
        center_lat,
        center_zoom: i16::from(center_zoom),
    })
    .await?;

    update!(User::query().filter(User::id.eq(user.id)) {
        map_source: "archive",
        selected_archive_id: Some(archive.id),
    })
    .await?;

    if let Some(previous) = previous {
        let previous_path = previous.path.clone();
        previous.delete().await?;
        if previous_path != path {
            storage::disk(DISK)?.delete(&previous_path).await?;
        }
    }

    Ok(Redirect::to("/map").with(
        "status",
        format!(
            "Saved {} to Terra. It reopens next time you sign in.",
            archive.name
        ),
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SelectSource {
    /// `online`, `archive`, or `tiles:<id>` for an archive in a folder.
    #[validate(required, max_length(32))]
    source: String,
}

/// Remember which basemap the user picked, so it reopens after a restart.
pub async fn select_source(
    user: Authenticated<User>,
    folders: Section<TileFolders>,
    Valid(form): Valid<SelectSource>,
) -> laravel::Result<StatusCode> {
    match form.source.as_str() {
        "online" => {}
        "archive" if user.selected_archive_id.is_some() => {}
        "archive" => invalid!(source => "Save a PMTiles archive to Terra first."),
        other if tile_folders::can_select(&user, &folders, other).await? => {}
        _ => invalid!(source => "That basemap isn't available."),
    }

    update!(User::query().filter(User::id.eq(user.id)) { map_source: &form.source }).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Serve the user's archive with HTTP range support, so the map reads only
/// the directory and tiles it needs. Other users' archives are a 404.
pub async fn file(
    user: Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<FileResponse> {
    let archive = MapArchive::query()
        .filter(MapArchive::id.eq(id))
        .filter(MapArchive::user_id.eq(user.id))
        .first_or_fail()
        .await?;

    Ok(storage::disk(DISK)?
        .response(&archive.path)?
        .content_type("application/vnd.pmtiles"))
}
