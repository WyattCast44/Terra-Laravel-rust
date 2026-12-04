use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::{archives, auth, map, tile_folders};

pub fn routes(route: &mut Router) {
    route.get("/", map::home);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/map", map::show);
        route.post("/map/source", archives::select_source);
        route
            .post("/archives", archives::import)
            .middleware(LimitUploads::megabytes(archives::MAX_MEGABYTES + 1));
        route.get("/archives/{archive}/file", archives::file);
        route.post("/tile-folders", tile_folders::add);
        route.delete("/tile-folders/{folder}", tile_folders::remove);
        route.get("/tiles/{archive}/file", tile_folders::file);
        route.post("/logout", auth::logout);
    });
}
