use std::fs;
use std::path::{Path, PathBuf};

use app::models::{TileFolder, User};
use app::tiles;
use laravel::model::create;
use laravel::testing::prelude::*;

const FIXTURE: &str = "tests/fixtures/firenze.pmtiles";
const NOT_AN_ARCHIVE: &str = "tests/fixtures/not-an-archive.pmtiles";
const WATCHED: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/terra-watched-tiles");

/// The desktop configuration: folders on, with a watched folder.
fn desktop() -> Application {
    prepare_watched();
    app::testing::configure()
        .with_env("TILE_FOLDERS_ENABLED", "true")
        .with_env("TILE_FOLDER", WATCHED)
        .create()
}

/// The watched folder:
///
/// ```text
/// firenze.pmtiles            listed
/// europe/italy/copy.pmtiles  listed (a hard link, so a different path)
/// broken.pmtiles             skipped, with the reason
/// .hidden/secret.pmtiles     ignored
/// notes.txt                  ignored
/// ```
fn prepare_watched() {
    let root = Path::new(WATCHED);
    fs::create_dir_all(root.join("europe/italy")).unwrap();
    fs::create_dir_all(root.join(".hidden")).unwrap();
    place(FIXTURE, &root.join("firenze.pmtiles"));
    place(FIXTURE, &root.join("europe/italy/copy.pmtiles"));
    place(FIXTURE, &root.join(".hidden/secret.pmtiles"));
    place(NOT_AN_ARCHIVE, &root.join("broken.pmtiles"));
    fs::write(root.join("notes.txt"), "not an archive").unwrap();
}

/// Link the fixture into place once. Tests run in parallel, so link to a
/// temporary name and rename it over the target.
fn place(source: &str, target: &Path) {
    if target.exists() {
        return;
    }
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let temporary = target.with_extension(format!("tmp{}-{n}", std::process::id()));
    let _ = fs::remove_file(&temporary);
    fs::hard_link(source, &temporary)
        .or_else(|_| fs::copy(source, &temporary).map(|_| ()))
        .unwrap();
    fs::rename(&temporary, target).unwrap();
}

/// A folder of its own for a test, holding one archive.
fn own_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(&folder).unwrap();
    place(FIXTURE, &folder.join("added.pmtiles"));
    folder
}

fn id_of(path: &Path) -> String {
    tiles::id_for(&tiles::resolve(path))
}

/// A path that's absolute on this platform but doesn't exist.
fn missing_folder() -> &'static str {
    if cfg!(windows) {
        r"C:\definitely\not\a\terra\folder"
    } else {
        "/definitely/not/a/terra/folder"
    }
}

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

#[laravel::test]
async fn folders_are_off_unless_enabled(app: Application) {
    let user = user("demo@terra.test").await;

    app.get("/map")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_dont_see("Add a folder");

    app.post("/tile-folders")
        .acting_as(&user)
        .form([("path", "/tmp")])
        .await
        .assert_status(404);

    app.get("/tiles/0123456789abcdef/file")
        .acting_as(&user)
        .await
        .assert_status(404);
}

#[laravel::test(app = desktop)]
async fn the_watched_folder_is_listed_on_the_map(app: Application) {
    let user = user("demo@terra.test").await;
    let id = id_of(&Path::new(WATCHED).join("firenze.pmtiles"));
    let nested = id_of(&Path::new(WATCHED).join("europe/italy/copy.pmtiles"));

    app.get("/map")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Folders (2)")
        .assert_see("<span class=\"badge\">Watched</span>")
        .assert_see(&format!(
            "<option value=\"tiles:{id}\" >firenze.pmtiles</option>"
        ))
        .assert_see(&format!(
            "<option value=\"tiles:{nested}\" >europe/italy/copy.pmtiles</option>"
        ))
        .assert_see(&format!("/tiles/{id}/file"))
        .assert_see("<code>broken.pmtiles</code>:")
        .assert_dont_see("secret.pmtiles")
        .assert_dont_see("notes.txt");
}

#[laravel::test(app = desktop)]
async fn folder_archives_are_read_with_ranges(app: Application) {
    let user = user("demo@terra.test").await;
    let id = id_of(&Path::new(WATCHED).join("firenze.pmtiles"));

    // No scan has to happen first: the route finds the archive itself.
    app.get(format!("/tiles/{id}/file"))
        .acting_as(&user)
        .header("range", "bytes=0-126")
        .await
        .assert_status(206)
        .assert_header("content-range", "bytes 0-126/6601156")
        .assert_header("content-type", "application/vnd.pmtiles");

    app.get("/tiles/0123456789abcdef/file")
        .acting_as(&user)
        .await
        .assert_status(404);

    // A file that isn't an archive was skipped, so it has no route.
    let broken = id_of(&Path::new(WATCHED).join("broken.pmtiles"));
    app.get(format!("/tiles/{broken}/file"))
        .acting_as(&user)
        .await
        .assert_status(404);
}

#[laravel::test(app = desktop)]
async fn a_folder_can_be_added(app: Application) -> laravel::Result<()> {
    let user = user("demo@terra.test").await;
    let folder = own_folder("terra-added-folder");

    app.post("/tile-folders")
        .acting_as(&user)
        .from("/map")
        .form([("path", "relative/maps")])
        .await
        .assert_invalid_messages(&[("path", "full path")]);

    app.post("/tile-folders")
        .acting_as(&user)
        .from("/map")
        .form([("path", missing_folder())])
        .await
        .assert_invalid_messages(&[("path", "There's no folder at")]);

    app.post("/tile-folders")
        .acting_as(&user)
        .from("/map")
        .form([("path", WATCHED)])
        .await
        .assert_invalid_messages(&[("path", "already on the list")]);

    app.post("/tile-folders")
        .acting_as(&user)
        .form([("path", folder.to_str().unwrap())])
        .await
        .assert_redirect_to("/map")
        .assert_session_has("status", "Added terra-added-folder: 1 PMTiles archive.");

    let saved = TileFolder::first_where(TileFolder::user_id.eq(user.id))
        .await?
        .unwrap();
    assert_eq!(Path::new(&saved.path), tiles::resolve(&folder));

    let id = id_of(&folder.join("added.pmtiles"));
    app.get("/map")
        .acting_as(&user)
        .await
        .assert_see("Folders (3)")
        .assert_see(&format!("/tiles/{id}/file"));

    app.post("/tile-folders")
        .acting_as(&user)
        .from("/map")
        .form([("path", folder.to_str().unwrap())])
        .await
        .assert_invalid_messages(&[("path", "already on the list")]);

    Ok(())
}

#[laravel::test(app = desktop)]
async fn added_folders_belong_to_their_user(app: Application) {
    let owner = user("owner@terra.test").await;
    let other = user("other@terra.test").await;
    let folder = own_folder("terra-owned-folder");
    let id = id_of(&folder.join("added.pmtiles"));

    app.post("/tile-folders")
        .acting_as(&owner)
        .form([("path", folder.to_str().unwrap())])
        .await;

    app.get(format!("/tiles/{id}/file"))
        .acting_as(&owner)
        .await
        .assert_ok();

    app.get(format!("/tiles/{id}/file"))
        .acting_as(&other)
        .await
        .assert_status(404);

    // The watched folder is shared by everyone on this Mac.
    let watched = id_of(&Path::new(WATCHED).join("firenze.pmtiles"));
    app.get(format!("/tiles/{watched}/file"))
        .acting_as(&other)
        .header("range", "bytes=0-126")
        .await
        .assert_status(206);
}

#[laravel::test(app = desktop)]
async fn a_folder_can_be_removed(app: Application) -> laravel::Result<()> {
    let owner = user("owner@terra.test").await;
    let other = user("other@terra.test").await;
    let folder = own_folder("terra-removed-folder");

    app.post("/tile-folders")
        .acting_as(&owner)
        .form([("path", folder.to_str().unwrap())])
        .await;
    let saved = TileFolder::first_where(TileFolder::user_id.eq(owner.id))
        .await?
        .unwrap();

    app.delete(format!("/tile-folders/{}", saved.id))
        .acting_as(&other)
        .await
        .assert_status(404);

    app.delete(format!("/tile-folders/{}", saved.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/map")
        .assert_session_has(
            "status",
            "Removed terra-removed-folder from the list. Its files weren't changed.",
        );

    assert!(TileFolder::find(saved.id).await?.is_none());
    assert!(folder.join("added.pmtiles").exists());

    let id = id_of(&folder.join("added.pmtiles"));
    app.get(format!("/tiles/{id}/file"))
        .acting_as(&owner)
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test(app = desktop)]
async fn a_folder_archive_can_be_the_chosen_basemap(app: Application) {
    let user = user("demo@terra.test").await;
    let id = id_of(&Path::new(WATCHED).join("firenze.pmtiles"));

    app.post("/map/source")
        .acting_as(&user)
        .header("accept", "application/json")
        .json(serde_json::json!({ "source": "tiles:0123456789abcdef" }))
        .await
        .assert_status(422);

    app.post("/map/source")
        .acting_as(&user)
        .json(serde_json::json!({ "source": format!("tiles:{id}") }))
        .await
        .assert_status(204);

    let user = reload(&user).await;
    assert_eq!(user.map_source, format!("tiles:{id}"));

    app.get("/map")
        .acting_as(&user)
        .await
        .assert_see(&format!("<option value=\"tiles:{id}\" selected>"));
}
