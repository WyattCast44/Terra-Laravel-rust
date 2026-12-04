use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::model;

use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Describe the application. Both the hosted and the desktop builds run this
/// same configuration; everything that differs between them comes from the
/// environment (see `.env.example`).
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_views(|views, _| {
            views.share("revision", crate::revision::REVISION);
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).health("/up");
        })
}
