use app::models::{MapArchive, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const FIXTURE: &str = "tests/fixtures/firenze.pmtiles";
const NOT_AN_ARCHIVE: &str = "tests/fixtures/not-an-archive.pmtiles";
const FIXTURE_SIZE: u64 = 6_601_156;

async fn user(email: &str) -> User {
    create!(User {
        name: "Terra Demo",
        email,
        password: "terra-demo-pass"
    })
    .await
    .unwrap()
}

async fn reload(user: &User) -> User {
    User::find_or_fail(user.id).await.unwrap()
}

async fn import(app: &Application, user: &User, path: &str) {
    app.post("/archives")
        .acting_as(user)
        .from("/map")
        .attach("archive", Attachment::from_path(path))
        .await;
}

#[laravel::test]
async fn a_valid_archive_is_stored_and_selected(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("archives")?;
    let user = user("demo@terra.test").await;

    app.post("/archives")
        .acting_as(&user)
        .attach("archive", Attachment::from_path(FIXTURE))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("Saved firenze.pmtiles to Terra.");

    let archive = MapArchive::first_where(MapArchive::user_id.eq(user.id))
        .await?
        .unwrap();
    assert_eq!(archive.name, "firenze.pmtiles");
    assert_eq!(archive.tile_type, "mvt");
    assert_eq!((archive.min_zoom, archive.max_zoom), (0, 15));
    assert_eq!(archive.size as u64, FIXTURE_SIZE);
    assert!((archive.west - 11.221_144).abs() < 1e-5);
    disk.assert_exists(&archive.path).await;

    let user = reload(&user).await;
    assert_eq!(user.map_source, "archive");
    assert_eq!(user.selected_archive_id, Some(archive.id));

    app.get("/map")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Saved: firenze.pmtiles")
        .assert_see(&format!(
            "data-archive-url=\"/archives/{}/file\"",
            archive.id
        ));

    Ok(())
}

#[laravel::test]
async fn an_invalid_archive_keeps_the_previous_selection(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("archives")?;
    let user = user("demo@terra.test").await;

    import(&app, &user, FIXTURE).await;
    let before = MapArchive::first_where(MapArchive::user_id.eq(user.id))
        .await?
        .unwrap();
    let user = reload(&user).await;

    app.post("/archives")
        .acting_as(&user)
        .from("/map")
        .attach("archive", Attachment::from_path(NOT_AN_ARCHIVE))
        .follow_redirects()
        .await
        .assert_see("The file is too small to be a PMTiles archive.")
        .assert_see("Still using firenze.pmtiles.");

    let archives = MapArchive::query()
        .filter(MapArchive::user_id.eq(user.id))
        .get()
        .await?;
    assert_eq!(archives.len(), 1);
    assert_eq!(archives[0].id, before.id);
    disk.assert_exists(&before.path).await;
    assert_eq!(reload(&user).await.selected_archive_id, Some(before.id));

    Ok(())
}

#[laravel::test]
async fn a_new_archive_replaces_the_previous_one(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("archives")?;
    let user = user("demo@terra.test").await;

    import(&app, &user, FIXTURE).await;
    let first = MapArchive::first_where(MapArchive::user_id.eq(user.id))
        .await?
        .unwrap();
    import(&app, &user, FIXTURE).await;

    let archives = MapArchive::query()
        .filter(MapArchive::user_id.eq(user.id))
        .get()
        .await?;
    assert_eq!(archives.len(), 1);
    assert_ne!(archives[0].id, first.id);
    disk.assert_missing(&first.path).await;
    disk.assert_exists(&archives[0].path).await;

    Ok(())
}

#[laravel::test]
async fn archive_reads_are_partial_and_private(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("archives")?;
    let owner = user("demo@terra.test").await;
    let other = user("other@terra.test").await;

    import(&app, &owner, FIXTURE).await;
    let archive = MapArchive::first_where(MapArchive::user_id.eq(owner.id))
        .await?
        .unwrap();
    let url = format!("/archives/{}/file", archive.id);

    app.get(&url)
        .acting_as(&owner)
        .header("range", "bytes=0-126")
        .await
        .assert_status(206)
        .assert_header("content-range", &format!("bytes 0-126/{FIXTURE_SIZE}"))
        .assert_header("content-length", "127")
        .assert_header("content-type", "application/vnd.pmtiles");

    app.get(&url).acting_as(&other).await.assert_not_found();
    app.get(&url).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_chosen_source_is_remembered(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("archives")?;
    let user = user("demo@terra.test").await;

    app.post("/map/source")
        .acting_as(&user)
        .header("accept", "application/json")
        .json(serde_json::json!({ "source": "archive" }))
        .await
        .assert_status(422);

    import(&app, &user, FIXTURE).await;

    app.post("/map/source")
        .acting_as(&user)
        .json(serde_json::json!({ "source": "online" }))
        .await
        .assert_status(204);
    let user = reload(&user).await;
    assert_eq!(user.map_source, "online");

    app.get("/map")
        .acting_as(&user)
        .await
        .assert_see("<option value=\"online\" selected>");

    Ok(())
}

#[laravel::test]
async fn opening_a_file_happens_on_the_device_and_saving_is_opt_in(app: Application) {
    let user = user("demo@terra.test").await;

    // The file input isn't submitted when a file is chosen: the page reads it
    // locally. Saving is a separate button, hidden until a file is open, and
    // the page knows the upload limit so it can say when a file is too large
    // to save.
    app.get("/map")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Open PMTiles…")
        .assert_see("id=\"archive-save\" type=\"submit\" hidden")
        .assert_see(&format!("data-max-bytes=\"{}\"", 512 * 1024 * 1024));
}
