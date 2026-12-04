fn main() {
    // The splash page's only command. Declaring it generates an `allow-retry`
    // permission, so the capability can grant exactly that.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["retry"])),
    )
    .expect("failed to run tauri-build");
}
