use std::process::ExitCode;

fn main() -> ExitCode {
    exit_with_parent();

    app::configure().run()
}

/// When the desktop app starts the server, it passes its own process id in
/// `TERRA_PARENT_PID`. The app stops the server when it quits, but if the app
/// is killed or crashes it can't, so the server watches for that itself and
/// exits once its parent is gone. The hosted build never sets the variable.
#[cfg(unix)]
fn exit_with_parent() {
    let Some(parent) = std::env::var("TERRA_PARENT_PID")
        .ok()
        .and_then(|pid| pid.parse::<u32>().ok())
    else {
        return;
    };

    std::thread::spawn(move || {
        loop {
            // An orphaned process is adopted by launchd or init, so its parent
            // id changes.
            if std::os::unix::process::parent_id() != parent {
                std::process::exit(0);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

#[cfg(not(unix))]
fn exit_with_parent() {}
