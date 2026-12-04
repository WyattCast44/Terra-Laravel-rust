fn main() {
    // The app's commands. Declaring them generates an `allow-<command>`
    // permission for each, so a capability can grant exactly those: the
    // splash page may retry; the map page may pick and show folders.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["retry", "pick_tile_folder", "show_folder"]),
    ))
    .expect("failed to run tauri-build");
}
