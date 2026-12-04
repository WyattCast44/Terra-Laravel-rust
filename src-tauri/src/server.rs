//! Runs the bundled Terra server: the same binary Laravel Cloud runs, built
//! from the same revision, configured for one user on this Mac.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// The variables the server keeps from the app's environment. Everything
/// else is cleared, so a stray `DATABASE_URL` can't point it elsewhere.
/// Windows programs need their system variables: without `SystemRoot`,
/// for one, networking can fail to start.
#[cfg(unix)]
const INHERITED: &[&str] = &["HOME", "PATH", "TMPDIR", "USER", "LANG"];
#[cfg(windows)]
const INHERITED: &[&str] = &[
    "PATH",
    "PATHEXT",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "USERNAME",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
];

/// How long the server may take to answer `/up` after it starts.
const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// How long the server may take to stop after `SIGTERM` before it's killed.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// Rotate the log once it passes this size, keeping one older file.
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// Where the server binary, its read-only files and the user's data live.
pub struct Paths {
    /// The sidecar binary, next to the app's own executable.
    pub sidecar: PathBuf,
    /// The server's base path: `public/` and `resources/views/`, inside the
    /// app bundle and read-only.
    pub base: PathBuf,
    /// The app's data directory: `~/Library/Application Support/Terra` on
    /// macOS, `%LOCALAPPDATA%\dev.terra.desktop` on Windows.
    pub data: PathBuf,
}

impl Paths {
    fn database(&self) -> PathBuf {
        self.data.join("terra.sqlite")
    }

    fn archives(&self) -> PathBuf {
        self.data.join("archives")
    }

    /// The watched tile folder: archives dropped here appear on the map.
    pub fn tiles(&self) -> PathBuf {
        self.data.join("Tiles")
    }

    fn key(&self) -> PathBuf {
        self.data.join("app.key")
    }

    pub fn log(&self) -> PathBuf {
        self.data.join("logs").join("server.log")
    }
}

/// Why the server couldn't start, worded for the person using the app.
#[derive(Debug)]
pub struct Failure {
    /// The heading, when it isn't "Terra couldn't start."
    pub title: Option<String>,
    pub message: String,
    pub details: Option<String>,
}

impl Failure {
    fn new(message: impl Into<String>) -> Self {
        Self {
            title: None,
            message: message.into(),
            details: None,
        }
    }

    fn details(mut self, details: impl ToString) -> Self {
        let details = details.to_string();
        if !details.trim().is_empty() {
            self.details = Some(details);
        }
        self
    }
}

/// A running server.
pub struct Server {
    child: Child,
    /// The write end of the server's stdin. The server exits when it closes
    /// (see `exit_with_parent` in the server's `main.rs`).
    stdin: Option<ChildStdin>,
    port: u16,
    /// Whether this launch created the database, so no account exists yet.
    pub first_run: bool,
}

impl Server {
    /// The origin the app's pages are served from, e.g. `http://127.0.0.1:52144`.
    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The process's exit status, once it has exited.
    pub fn exited(&mut self) -> Option<std::process::ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// Stop the server, then kill it if it hasn't exited in time. On macOS,
    /// `SIGTERM` lets it finish in-flight requests. Windows has no such signal,
    /// so there the app closes the server's stdin, which it exits on.
    pub fn stop(mut self) {
        if self.exited().is_some() {
            return;
        }

        if cfg!(unix) {
            terminate(&self.child);
        } else {
            drop(self.stdin.take());
        }

        let deadline = Instant::now() + STOP_TIMEOUT;
        while Instant::now() < deadline {
            if self.exited().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(unix)]
fn terminate(child: &Child) {
    // SAFETY: `kill` only sends a signal to the process id we started.
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
    }
}

#[cfg(not(unix))]
fn terminate(_child: &Child) {}

/// Prepare the data directory, the key and the database, then start the server
/// on a free loopback port and wait until it answers.
pub fn start(paths: &Paths) -> Result<Server, Failure> {
    check_bundle(paths)?;

    for dir in [
        paths.data.clone(),
        paths.archives(),
        paths.tiles(),
        paths.data.join("logs"),
    ] {
        fs::create_dir_all(&dir).map_err(|error| {
            Failure::new(format!(
                "Terra couldn't create its data folder at {}. Check that your account can write there.",
                dir.display()
            ))
            .details(error)
        })?;
    }
    rotate_log(&paths.log());
    write_tiles_readme(&paths.tiles());

    let first_run = !paths.database().exists();
    let key = load_or_create_key(paths)?;

    let migrate = run(paths, &key, &["migrate", "--force"])
        .map_err(|error| Failure::new("Terra couldn't start its server.").details(error))?;
    if !migrate.status.success() {
        return Err(Failure::new(format!(
            "Terra couldn't prepare its database at {}. If you copied this file from another \
             machine or a newer version of Terra, move it aside and try again.",
            paths.database().display()
        ))
        .details(output_text(&migrate)));
    }

    let port = free_port().map_err(|error| {
        Failure::new("Terra couldn't find a free local port for its server.").details(error)
    })?;

    let log = open_log(&paths.log()).map_err(|error| {
        Failure::new(format!(
            "Terra couldn't write its log at {}.",
            paths.log().display()
        ))
        .details(error)
    })?;

    let mut child = command(paths, &key, Some(port))
        .env("TERRA_EXIT_ON_STDIN_CLOSE", "1")
        .stdin(Stdio::piped())
        .stdout(
            log.try_clone()
                .map_err(|e| Failure::new("Terra couldn't start its server.").details(e))?,
        )
        .stderr(log)
        .spawn()
        .map_err(|error| Failure::new("Terra couldn't start its server.").details(error))?;

    let stdin = child.stdin.take();
    let mut server = Server {
        child,
        stdin,
        port,
        first_run,
    };

    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        if let Some(status) = server.exited() {
            return Err(
                Failure::new(format!("Terra's server stopped while starting ({status})."))
                    .details(log_tail(&paths.log())),
            );
        }

        if is_ready(port) {
            return Ok(server);
        }

        if Instant::now() > deadline {
            server.stop();
            return Err(Failure::new(format!(
                "Terra's server didn't respond within {} seconds.",
                READY_TIMEOUT.as_secs()
            ))
            .details(log_tail(&paths.log())));
        }

        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The parts of the bundle the server can't run without.
fn check_bundle(paths: &Paths) -> Result<(), Failure> {
    let reinstall = "Reinstall Terra, or rebuild it with `npm run desktop:build`.";

    if !paths.sidecar.is_file() {
        return Err(Failure::new(format!(
            "This copy of Terra is missing its server ({}). {reinstall}",
            paths.sidecar.display()
        )));
    }

    if !paths.base.join("public/build/manifest.json").is_file() {
        return Err(Failure::new(format!(
            "This copy of Terra is missing its map page assets ({}). {reinstall}",
            paths.base.join("public/build").display()
        )));
    }

    if paths.base.join("public/hot").exists() {
        return Err(Failure::new(
            "This copy of Terra was built while the Vite dev server was running, so its pages \
             would load from that server. Stop `npm run dev` and rebuild.",
        ));
    }

    Ok(())
}

/// The installation's own `APP_KEY`, generated on first launch. It never
/// leaves this Mac and is independent of the hosted key.
fn load_or_create_key(paths: &Paths) -> Result<String, Failure> {
    if let Ok(key) = fs::read_to_string(paths.key()) {
        let key = key.trim().to_owned();
        if !key.is_empty() {
            return Ok(key);
        }
    }

    let output = run(paths, "", &["key:generate", "--show"])
        .map_err(|error| Failure::new("Terra couldn't start its server.").details(error))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let key = text
        .split_whitespace()
        .find(|word| word.starts_with("base64:"))
        .map(str::to_owned);

    let Some(key) = key.filter(|_| output.status.success()) else {
        return Err(Failure::new("Terra couldn't generate its encryption key.")
            .details(output_text(&output)));
    };

    write_private(&paths.key(), &key).map_err(|error| {
        Failure::new(format!(
            "Terra couldn't save its encryption key at {}.",
            paths.key().display()
        ))
        .details(error)
    })?;

    Ok(key)
}

#[cfg(unix)]
fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(contents.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    fs::write(path, contents)
}

/// Run one console command, such as `migrate`, and wait for it.
fn run(paths: &Paths, key: &str, args: &[&str]) -> std::io::Result<Output> {
    let mut command = command(paths, key, None);
    command.args(args).stdin(Stdio::null());
    command.output()
}

/// The server's command with the desktop environment. Nothing is inherited
/// from the user's shell, so a stray `DATABASE_URL` or `.env` can't point the
/// app somewhere else.
fn command(paths: &Paths, key: &str, port: Option<u16>) -> Command {
    let mut command = Command::new(&paths.sidecar);
    command.env_clear();

    for name in INHERITED {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }

    // The server is a console program; without this, Windows opens a
    // console window for it next to the app.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let port = port.unwrap_or(0);
    command
        .current_dir(&paths.base)
        .env("APP_NAME", "Terra")
        .env("APP_ENV", "production")
        .env("APP_DEBUG", "false")
        .env("APP_BASE_PATH", &paths.base)
        .env("APP_URL", format!("http://127.0.0.1:{port}"))
        .env("SERVER_HOST", "127.0.0.1")
        .env("SERVER_PORT", port.to_string())
        .env("SERVER_SHUTDOWN_TIMEOUT", "3")
        .env("DB_CONNECTION", "sqlite")
        .env("DATABASE_URL", sqlite_url(&paths.database()))
        .env("SESSION_DRIVER", "database")
        .env("SESSION_SECURE_COOKIE", "false")
        .env("CACHE_STORE", "database")
        .env("QUEUE_CONNECTION", "sync")
        .env("ARCHIVE_PATH", paths.archives())
        .env("REGISTRATION_ENABLED", "true")
        .env("TILE_FOLDERS_ENABLED", "true")
        .env("TILE_FOLDER", paths.tiles());

    if !key.is_empty() {
        command.env("APP_KEY", key);
    }

    command
}

/// A SQLite URL for a path such as `…/Application Support/Terra/terra.sqlite`.
/// The space is percent-encoded so the URL stays valid.
fn sqlite_url(path: &Path) -> String {
    // The driver percent-decodes what follows `sqlite://` and uses it as a
    // path, so `C:\Users\…` works as is on Windows. Only `%`, `?` and `#`
    // must be encoded; spaces are encoded for readability.
    let path = path
        .to_string_lossy()
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23")
        .replace(' ', "%20");
    format!("sqlite://{path}?mode=rwc")
}

/// A note in the watched folder saying what it's for. Written once, so the
/// user can delete it.
fn write_tiles_readme(tiles: &Path) {
    let marker = tiles.join(".terra");
    if marker.exists() {
        return;
    }
    let _ = fs::write(
        tiles.join("About this folder.txt"),
        "Put PMTiles archives (.pmtiles files) in this folder, or in folders inside it, \
         and they appear in Terra's basemap list the next time the map opens or reloads.\n\n\
         Terra reads them where they are and never changes them. To use archives kept \
         somewhere else, such as an external drive, add that folder from the map's \
         Folders menu instead of copying the files here.\n",
    );
    let _ = fs::write(marker, "");
}

fn free_port() -> std::io::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// Whether `/up` answers `200`.
fn is_ready(port: u16) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(200)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));

    let request =
        format!("GET /up HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }

    let mut status = [0u8; 12];
    stream.read_exact(&mut status).is_ok() && status.ends_with(b" 200")
}

fn open_log(path: &Path) -> std::io::Result<File> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        file,
        "\n--- Terra {} ({}) starting server ---",
        env!("CARGO_PKG_VERSION"),
        env!("TERRA_REVISION")
    )?;
    Ok(file)
}

fn rotate_log(path: &Path) {
    if fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_LOG_BYTES) {
        let _ = fs::rename(path, path.with_extension("log.1"));
    }
}

/// The end of the log, for the error page.
fn log_tail(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let start = text.rfind("--- Terra").unwrap_or(0);
    let lines: Vec<&str> = text[start..].lines().skip(1).collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

fn output_text(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}
