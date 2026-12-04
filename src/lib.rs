//! Terra: a Laravel Rust application served by Laravel Cloud and packaged
//! for macOS, built from one source revision.

mod app;
mod config;
mod console;
pub mod http;
pub mod models;
pub mod pmtiles;
pub mod revision;
pub mod routes;
pub mod testing;
pub mod tiles;

pub use app::configure;
