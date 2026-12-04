use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::prelude::*;
use laravel::view::View;

use crate::config::map::MapConfig;
use crate::http::handlers::archives;
use crate::models::{MapArchive, User};

/// Signed-in users go to the map, everyone else to the sign-in form.
pub async fn home(auth: Auth<User>) -> laravel::Result<Redirect> {
    if auth.check().await? {
        Ok(Redirect::to("/map"))
    } else {
        Ok(Redirect::to("/login"))
    }
}

/// The protected MapLibre page, opened on the source the user last chose.
#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>, map: Section<MapConfig>) -> laravel::Result<View> {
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

    let source = if archive.is_some() && user.map_source == "archive" {
        "archive"
    } else {
        "online"
    };

    Ok(view(
        "map",
        data! {
            user => &*user,
            map => &*map,
            archive,
            source,
            max_upload_bytes => archives::MAX_MEGABYTES * 1024 * 1024,
        },
    ))
}
