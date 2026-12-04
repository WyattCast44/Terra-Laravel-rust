use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::tile_folders::TileFolders;
use crate::revision::REVISION;

/// Print what this build is and how it's configured, for the step 5 demo
/// record: the source revision, the environment, the database driver and
/// where archives are kept. Prints no secrets or connection details.
#[command("terra:about")]
pub async fn about(console: &mut Console, folders: Section<TileFolders>) -> laravel::Result<()> {
    let env = |name: &str| std::env::var(name).unwrap_or_default();

    let database = env("DATABASE_URL")
        .split_once("://")
        .map(|(scheme, _)| scheme.to_owned())
        .unwrap_or_else(|| env("DB_CONNECTION"));

    let archives = if env("ARCHIVE_PATH").is_empty() {
        "the attached `archives` bucket, or storage/app/archives".to_owned()
    } else {
        env("ARCHIVE_PATH")
    };

    let tile_folders = if folders.enabled {
        format!(
            "on, watching {}",
            folders.default_folder.as_deref().unwrap_or("no folder")
        )
    } else {
        "off".to_owned()
    };

    console.line(format!("Revision      {REVISION}"));
    console.line(format!("Version       {}", env!("CARGO_PKG_VERSION")));
    console.line(format!(
        "Built for     {}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    ));
    console.line(format!("Environment   {}", laravel::config().app.env));
    console.line(format!(
        "Database      {}",
        if database.is_empty() {
            "not set"
        } else {
            &database
        }
    ));
    console.line(format!("Archives      {archives}"));
    console.line(format!("Tile folders  {tile_folders}"));

    Ok(())
}
