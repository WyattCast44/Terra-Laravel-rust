use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{auth, map};

pub fn routes(route: &mut Router) {
    route.get("/", map::home);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/map", map::show);
        route.post("/logout", auth::logout);
    });
}
