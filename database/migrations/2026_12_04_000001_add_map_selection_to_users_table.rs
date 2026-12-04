use laravel::db::AnyTransaction;

/// Each user's basemap choice, so the map reopens on the same source after
/// a restart or redeploy.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("map_source").length(16).default("online");
            table
                .foreign_id("selected_archive_id")
                .nullable()
                .references("map_archives")
                .null_on_delete();
        })
        .await
}
