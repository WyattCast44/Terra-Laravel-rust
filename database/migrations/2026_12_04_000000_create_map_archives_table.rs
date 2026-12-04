use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("map_archives", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("path");
            table.big_integer("size");
            table.string("tile_type").length(16);
            table.small_integer("min_zoom");
            table.small_integer("max_zoom");
            table.double("west");
            table.double("south");
            table.double("east");
            table.double("north");
            table.double("center_lon");
            table.double("center_lat");
            table.small_integer("center_zoom");
            table.timestamps();
        })
        .await
}
