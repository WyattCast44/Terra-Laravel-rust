use laravel::model::model;
use laravel::time::Timestamp;

/// A folder of PMTiles archives a user added. The archives stay where they
/// are; the map reads them in place.
#[model]
pub struct TileFolder {
    pub id: i64,
    pub user_id: i64,
    pub path: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
