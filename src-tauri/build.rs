use std::process::Command;

fn main() {
    // The source revision, as the server's build.rs works it out, so the log
    // shows which build of the app started which build of the server.
    println!("cargo::rerun-if-env-changed=TERRA_REVISION");
    println!("cargo::rerun-if-changed=../.git/HEAD");
    println!("cargo::rerun-if-changed=../.git/index");
    println!("cargo::rustc-env=TERRA_REVISION={}", revision());

    // The app's commands. Declaring them generates an `allow-<command>`
    // permission for each, so a capability can grant exactly those: the
    // splash page may retry; the map page may pick and show folders.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["retry", "pick_tile_folder", "show_folder"]),
    ))
    .expect("failed to run tauri-build");
}

fn revision() -> String {
    if let Ok(revision) = std::env::var("TERRA_REVISION")
        && !revision.trim().is_empty()
    {
        return revision.trim().to_owned();
    }

    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };

    let Some(commit) = git(&["rev-parse", "--short=12", "HEAD"]) else {
        return "unknown".to_owned();
    };
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
        .is_some_and(|status| !status.is_empty());

    if dirty {
        format!("{commit}-modified")
    } else {
        commit
    }
}
