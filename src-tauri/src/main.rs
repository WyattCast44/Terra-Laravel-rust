//! Terra for macOS. Starts the bundled Terra server on a free loopback port,
//! waits for it, opens the map in the window, and stops the server on quit.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod folders;
mod server;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder};

use server::{Failure, Paths, Server};

const WINDOW: &str = "main";

#[derive(Default)]
struct Desktop {
    server: Mutex<Option<Server>>,
    /// The origin the window may navigate to, once the server is up.
    origin: Arc<Mutex<Option<String>>>,
    starting: AtomicBool,
    quitting: AtomicBool,
}

fn main() {
    let app = tauri::Builder::default()
        .manage(Desktop::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            retry,
            folders::pick_tile_folder,
            folders::show_folder
        ])
        .setup(|app| {
            let origin = app.state::<Desktop>().origin.clone();

            WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
                .title("Terra")
                .inner_size(1280.0, 820.0)
                .min_inner_size(720.0, 480.0)
                .on_navigation(move |url| allow_navigation(url, &origin))
                .build()?;

            start_server(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build Terra");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            let desktop = app.state::<Desktop>();
            desktop.quitting.store(true, Ordering::SeqCst);
            if let Some(server) = desktop.server.lock().unwrap().take() {
                server.stop();
            }
        }
    });
}

/// The splash page's "Try again" button.
#[tauri::command]
fn retry(app: AppHandle) {
    show_splash(&app, None);
    start_server(app);
}

/// Start the server in the background, then open the map or show why it
/// couldn't start.
fn start_server(app: AppHandle) {
    let desktop = app.state::<Desktop>();
    if desktop.starting.swap(true, Ordering::SeqCst) {
        return;
    }

    std::thread::spawn(move || {
        let desktop = app.state::<Desktop>();
        let paths = match paths(&app) {
            Ok(paths) => paths,
            Err(failure) => {
                desktop.starting.store(false, Ordering::SeqCst);
                return show_splash(&app, Some((failure, None)));
            }
        };

        match server::start(&paths) {
            Ok(server) => {
                let origin = server.origin();
                // The first launch has no account yet, so open sign-up.
                let page = if server.first_run {
                    "/register"
                } else {
                    "/map"
                };

                *desktop.origin.lock().unwrap() = Some(origin.clone());
                *desktop.server.lock().unwrap() = Some(server);
                desktop.starting.store(false, Ordering::SeqCst);

                if let Some(window) = app.get_webview_window(WINDOW) {
                    let _ = window.navigate(Url::parse(&format!("{origin}{page}")).unwrap());
                }

                watch_server(app.clone(), paths);
            }
            Err(failure) => {
                desktop.starting.store(false, Ordering::SeqCst);
                show_splash(&app, Some((failure, Some(paths))));
            }
        }
    });
}

/// If the server stops while the app is open, go back to the splash page and
/// say so, rather than leaving a page that can't load.
fn watch_server(app: AppHandle, paths: Paths) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(500));

            let desktop = app.state::<Desktop>();
            if desktop.quitting.load(Ordering::SeqCst) {
                return;
            }

            let mut guard = desktop.server.lock().unwrap();
            let Some(server) = guard.as_mut() else {
                return;
            };
            let Some(status) = server.exited() else {
                continue;
            };

            guard.take();
            drop(guard);
            *desktop.origin.lock().unwrap() = None;

            let failure = Failure {
                title: Some("Terra's server stopped.".into()),
                message: format!(
                    "It stopped unexpectedly ({status}). Try again to restart it; your account and saved archives are kept."
                ),
                details: None,
            };
            return show_splash(&app, Some((failure, Some(paths))));
        }
    });
}

fn paths(app: &AppHandle) -> Result<Paths, Failure> {
    let resolve = |result: tauri::Result<std::path::PathBuf>, what: &str| {
        result.map_err(|error| Failure {
            title: None,
            message: format!("Terra couldn't find its {what}."),
            details: Some(error.to_string()),
        })
    };

    let exe = resolve(
        std::env::current_exe().map_err(tauri::Error::from),
        "executable",
    )?;
    let sidecar = exe.with_file_name(format!("terra-server{}", std::env::consts::EXE_SUFFIX));

    Ok(Paths {
        sidecar,
        base: resolve(app.path().resource_dir(), "resources folder")?.join("server"),
        data: data_dir(app)?,
    })
}

/// Where the app keeps its key, database, archives, Tiles folder and log.
///
/// - macOS: `~/Library/Application Support/Terra`.
/// - Windows: `%LOCALAPPDATA%\dev.terra.desktop`, the app's own local data
///   folder. Local rather than roaming, since archives can be large, and
///   apart from the install folder, so uninstalling keeps the data unless
///   the user asks the uninstaller to remove it.
fn data_dir(app: &AppHandle) -> Result<std::path::PathBuf, Failure> {
    let path = if cfg!(windows) {
        app.path().app_local_data_dir()
    } else {
        app.path().local_data_dir().map(|dir| dir.join("Terra"))
    };

    path.map_err(|error| Failure {
        title: None,
        message: "Terra couldn't find its data folder.".to_owned(),
        details: Some(error.to_string()),
    })
}

/// Load the splash page, with a failure to report if there is one.
fn show_splash(app: &AppHandle, failure: Option<(Failure, Option<Paths>)>) {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return;
    };

    let mut url = splash_url();
    if let Some((failure, paths)) = failure {
        let report = serde_json::json!({
            "title": failure.title,
            "message": failure.message,
            "details": failure.details,
            "log": paths.map(|paths| paths.log().display().to_string()),
        });
        url.set_fragment(Some(&format!(
            "error={}",
            url::form_urlencoded::byte_serialize(report.to_string().as_bytes()).collect::<String>()
        )));
    }

    let _ = window.navigate(url);
}

fn splash_url() -> Url {
    if cfg!(windows) {
        Url::parse("http://tauri.localhost/index.html").unwrap()
    } else {
        Url::parse("tauri://localhost/index.html").unwrap()
    }
}

/// The window may show the app's own splash page and the local server's
/// pages, nothing else. Other web links open in the default browser.
fn allow_navigation(url: &Url, origin: &Mutex<Option<String>>) -> bool {
    if url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost") {
        return true;
    }

    let server = origin.lock().unwrap().clone();
    if server.is_some_and(|origin| url.origin().ascii_serialization() == origin) {
        return true;
    }

    if matches!(url.scheme(), "http" | "https") {
        open_in_browser(url);
    }
    false
}

fn open_in_browser(url: &Url) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(url.as_str()).spawn();
}
