use laravel::db::AnyTransaction;

/// Folders a user added for the map to read PMTiles archives from (desktop
/// only), and room in `map_source` for a folder archive's id.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tile_folders", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // A path can be long, so it isn't indexed; duplicates are
            // checked when a folder is added.
            table.text("path");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table
                .string("map_source")
                .length(32)
                .default("online")
                .change();
        })
        .await
}
