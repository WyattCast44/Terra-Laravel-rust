use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

/// The `archives` disk holds imported PMTiles archives.
///
/// - Locally it is a private directory, `ARCHIVE_PATH`, which defaults to
///   `storage/app/archives`. The desktop app points it at its directory under
///   Application Support.
/// - On Laravel Cloud, attaching a private bucket named `archives` replaces
///   this disk automatically, so archives survive redeploys.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    let archive_path: String = env
        .get("ARCHIVE_PATH")
        .unwrap_or_else(|| "storage/app/archives".to_owned());

    filesystems.add_disk("archives", LocalDisk::new(archive_path));

    filesystems
}
