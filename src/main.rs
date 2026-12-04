use std::process::ExitCode;

fn main() -> ExitCode {
    exit_with_parent();

    app::configure().run()
}

/// When the desktop app starts the server, it sets `TERRA_EXIT_ON_STDIN_CLOSE`
/// and keeps the write end of the server's stdin open. The server exits as
/// soon as that pipe closes: when the app stops it on quit, and also when the
/// app is killed or crashes, since the operating system closes the pipe then.
/// This works the same on macOS and Windows, which has no `SIGTERM`.
///
/// The hosted build never sets the variable, so its stdin is left alone.
fn exit_with_parent() {
    if std::env::var_os("TERRA_EXIT_ON_STDIN_CLOSE").is_none() {
        return;
    }

    std::thread::spawn(|| {
        use std::io::Read;

        let mut stdin = std::io::stdin();
        let mut buffer = [0u8; 64];
        // Anything written is ignored; only the end of the stream matters.
        while matches!(stdin.read(&mut buffer), Ok(n) if n > 0) {}
        std::process::exit(0);
    });
}
