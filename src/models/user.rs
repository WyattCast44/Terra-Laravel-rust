use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::model;
use laravel::time::Timestamp;

/// A person who can sign in. Each environment (hosted, desktop) has its own
/// users table and its own demo account.
#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// `online`, or `archive` for the selected PMTiles archive.
    #[default]
    pub map_source: String,
    pub selected_archive_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
