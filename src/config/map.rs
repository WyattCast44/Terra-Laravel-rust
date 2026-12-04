use laravel::config::Section;
use serde::Serialize;

/// The online basemap. One raster tile source, configured per environment.
///
/// The default is OpenStreetMap's standard tiles, which suit light testing
/// under the OSM tile usage policy. Point `MAP_ONLINE_TILES` at another
/// provider for anything heavier.
#[derive(Clone, Debug, Section, Serialize)]
pub struct MapConfig {
    /// Tile URL template with `{z}`, `{x}` and `{y}` placeholders.
    #[env(
        "MAP_ONLINE_TILES",
        default = "https://tile.openstreetmap.org/{z}/{x}/{y}.png"
    )]
    pub online_tiles: String,

    /// Attribution shown on the map for the online source.
    #[env("MAP_ONLINE_ATTRIBUTION", default = "© OpenStreetMap contributors")]
    pub online_attribution: String,

    /// Highest zoom level the online source serves.
    #[env("MAP_ONLINE_MAX_ZOOM", default = 19)]
    pub online_max_zoom: u8,
}
