use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::prelude::*;
use laravel::view::View;

use crate::config::map::MapConfig;
use crate::models::User;

/// Signed-in users go to the map, everyone else to the sign-in form.
pub async fn home(auth: Auth<User>) -> laravel::Result<Redirect> {
    if auth.check().await? {
        Ok(Redirect::to("/map"))
    } else {
        Ok(Redirect::to("/login"))
    }
}

/// The protected MapLibre page.
#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>, map: Section<MapConfig>) -> View {
    view("map", data! { user => &*user, map => &*map })
}
