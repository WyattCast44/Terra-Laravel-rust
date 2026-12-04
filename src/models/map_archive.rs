use laravel::model::model;
use laravel::time::Timestamp;

/// An imported PMTiles archive. The file lives on the `archives` disk at
/// `path`; the header fields are kept so the map can frame the archive
/// without reading it first.
#[model]
pub struct MapArchive {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub path: String,
    pub size: i64,
    pub tile_type: String,
    pub min_zoom: i16,
    pub max_zoom: i16,
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
    pub center_lon: f64,
    pub center_lat: f64,
    pub center_zoom: i16,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
