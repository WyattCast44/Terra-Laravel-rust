# Terra desktop: macOS and Windows

The desktop app is a [Tauri 2](https://v2.tauri.app) shell around the same Terra server that runs on Laravel Cloud, built from the same revision. It has two targets:

| | macOS | Windows |
| --- | --- | --- |
| Machines | Apple silicon, macOS 13 or later | x64, Windows 10 or 11 (Windows on Arm runs it under emulation) |
| WebView | WKWebView, part of macOS | WebView2 (Edge), part of Windows 11 and current Windows 10 |
| Package | `Terra.app` and a `.dmg` | A per-user NSIS installer, `Terra_0.1.0_x64-setup.exe`; no administrator rights needed |
| Data folder | `~/Library/Application Support/Terra` | `%LOCALAPPDATA%\dev.terra.desktop` |

Each platform's app is built on that platform: a Mac builds the Mac app, Windows builds the Windows installer. The GitHub workflow builds both.

## What's where

| Path | What it is |
| --- | --- |
| `src-tauri/` | The Tauri app: starts the server, opens the map, stops the server on quit |
| `src-tauri/src/server.rs` | Prepares the data folder, key and database, then starts the server and waits for it |
| `src-tauri/ui/` | The page shown while the server starts, or when it can't |
| `src-tauri/tauri.windows.conf.json` | Windows-only settings: the NSIS installer |
| `scripts/prepare-sidecar.mjs` | Builds the frontend and the server binary, and puts the binary where Tauri bundles it. Node runs it on both platforms. |
| `.github/workflows/desktop.yml` | Builds the Mac app and the Windows installer on GitHub-hosted machines, when you run it by hand |

## Build it on the Mac

Prerequisites: the Xcode Command Line Tools (`xcode-select --install`), [rustup](https://rustup.rs), and Node.js 22 or later.

```shell
npm ci
npm run desktop:build:mac
```

`desktop:build:mac` runs `tauri build --target aarch64-apple-darwin`. Before Tauri compiles the app, it runs `scripts/prepare-sidecar.mjs`, which builds `public/build` and the release `terra` binary from the same checkout. The results:

- `src-tauri/target/aarch64-apple-darwin/release/bundle/macos/Terra.app`
- `src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/Terra_0.1.0_aarch64.dmg`

Drag `Terra.app` to Applications. The first build takes several minutes; later ones are faster.

`npm run desktop:build` builds for whatever machine you're on. To run the app without bundling while you work on it, use `npm run desktop:dev`. That builds a debug server and opens the app from `src-tauri/target/debug`.

## Build it on Windows

Prerequisites:

- Windows 10 or 11, x64
- [Visual Studio 2022 Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload
- [rustup](https://rustup.rs), with its default MSVC toolchain
- Node.js 22 or later
- WebView2, which Windows 11 and current Windows 10 already have

In PowerShell or Command Prompt:

```shell
npm ci
npm run desktop:build:windows
```

The installer is at `src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\Terra_0.1.0_x64-setup.exe`. Tauri downloads NSIS the first time. Run the installer: it installs Terra for the current user and adds it to the Start menu, with no administrator prompt.

## Build the Windows installer on the Mac

The Mac can build the Windows installer too, so you don't have to pay for a Windows runner. Tauri calls this cross-compiling experimental. [cargo-xwin](https://github.com/rust-cross/cargo-xwin) downloads Microsoft's Windows libraries the first time (about 1 GB, kept in `~/Library/Caches/cargo-xwin`) and links with LLVM.

Setup, once:

```shell
brew install nsis llvm
cargo install --locked cargo-xwin
rustup target add x86_64-pc-windows-msvc
```

Homebrew's LLVM isn't on `PATH` by default. Add it in the shell you build from (on Intel Macs the prefix is `/usr/local`):

```shell
export PATH="/opt/homebrew/opt/llvm/bin:$PATH"
```

Then build:

```shell
npm ci
npm run desktop:build:windows:cross
```

The installer is at `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Terra_0.1.0_x64-setup.exe`. Copy it to a Windows PC, or to Windows 11 on Arm in Parallels or VMware Fusion, which runs it through x64 emulation. That's fine for checking it works, but not for judging speed.

`scripts/prepare-sidecar.mjs` sees it's building for Windows on another system and builds the server with `cargo xwin` too. Expect these in the output; they're harmless:

- `lld-link: Cannot use debug info for 'libcmt.lib(…)' [LNK4099]`: Microsoft's debug symbols aren't downloaded.
- `Cross-platform compilation is experimental` and `skipping signing the installer`: the build isn't signed anyway.

The installer's contents are the same as a build on Windows. Both the app and the server link the Visual C++ runtime in, so the target PC doesn't need the Visual C++ Redistributable.

## Or build both on GitHub

In the repository's **Actions** tab, run **Desktop app** on the branch or commit you want, and pick **both**, **macos** or **windows**. It uploads:

- `Terra-<commit>-macos-aarch64.zip`, which holds `Terra.app`
- `Terra-<commit>-windows-x64-setup.exe`

The Windows job also runs the server's tests on Windows, after uploading the installer. The workflow only runs when you start it. On a private repository, macOS and Windows runner minutes count against your plan at a higher rate than Linux.

## Opening an unsigned app

Neither build is signed with a publisher certificate, so each operating system warns on first launch.

**macOS.** The app is ad-hoc signed, not signed with a Developer ID or notarized.

- **Built on the Mac:** it opens normally, because a local build isn't quarantined.
- **Downloaded (the zip from GitHub):** unzip it, move `Terra.app` to Applications, then run `xattr -dr com.apple.quarantine /Applications/Terra.app` once. Or open it, then choose **Open Anyway** in System Settings → Privacy & Security.

**Windows.** A downloaded installer may get a SmartScreen warning ("Windows protected your PC"). Choose **More info → Run anyway**. Signing it with a code-signing certificate would remove the warning; that's outside the proof of concept.

## How it starts and stops

1. The window opens on a "Starting the map server…" page.
2. The app creates its data folder if needed (`~/Library/Application Support/Terra` on macOS, `%LOCALAPPDATA%\dev.terra.desktop` on Windows), with this layout:

   | Path | What it is |
   | --- | --- |
   | `app.key` | This installation's `APP_KEY`, generated on first launch by `terra key:generate --show` and readable only by you. It never leaves the computer and is independent of the hosted key. |
   | `terra.sqlite` | Accounts, sessions and the saved-archive record |
   | `archives/` | Archives saved to Terra |
   | `Tiles/` | The watched tile folder: `.pmtiles` files put here appear on the map (see below) |
   | `logs/server.log` | The server's output. It rotates at 5 MB, keeping one older file. |

3. It runs `terra migrate --force`, then starts the server on `127.0.0.1` with a free port. The server gets only the variables below, and nothing from your shell, so a stray `DATABASE_URL` can't point it elsewhere.
4. Once `GET /up` answers `200`, the window opens `/register` on the first launch (there's no account yet) and `/map` after that.
5. When you quit (⌘Q on macOS, or close the window), the app stops the server and waits up to 5 seconds before killing it. On macOS it sends `SIGTERM`, so the server finishes in-flight requests. Windows has no such signal, so there the app closes the server's input, and the server exits as soon as it sees that.
6. The app holds the server's input open the whole time it runs. If the app is killed or crashes, the operating system closes it, and the server exits within a second or two, on both platforms.

On Windows, the server runs without a console window, and the data folder stays when Terra is uninstalled, unless you tick the uninstaller's option to delete app data.

If the server can't start, or stops while the app is open, the window shows what went wrong, the log's location and a **Try again** button.

| Variable | Desktop value |
| --- | --- |
| `APP_ENV` / `APP_DEBUG` | `production` / `false` |
| `APP_KEY` | From `app.key` |
| `APP_URL`, `SERVER_HOST`, `SERVER_PORT` | `http://127.0.0.1:<port>`, `127.0.0.1`, the free port |
| `APP_BASE_PATH` | `Terra.app/Contents/Resources/server`, which holds `public/` and `resources/views/` (read-only) |
| `DATABASE_URL` | `sqlite://…/Application%20Support/Terra/terra.sqlite?mode=rwc` |
| `ARCHIVE_PATH` | `archives` in the data folder |
| `SESSION_DRIVER`, `CACHE_STORE` | `database` |
| `REGISTRATION_ENABLED` | `true`: the first account is created in the app |
| `TILE_FOLDERS_ENABLED` / `TILE_FOLDER` | `true` / `Tiles` in the data folder |
| `TERRA_EXIT_ON_STDIN_CLOSE` | `1`: exit when the app closes the server's input |
| `TERRA_PARENT_PID` | The app's process id, for the exit watchdog |

## Accounts and maps on the desktop

- **Account:** on first launch, create an account on the sign-up page. It works with no network connection, and it exists only on this computer.
- **Open PMTiles…:** reads the archive in place on the computer. Any size works, nothing is copied, and the map shows it straight away. It lasts until you leave the map page or quit.
- **Save to Terra:** copies the open archive into `archives` in the data folder (up to 512 MB) so the map reopens on it at the next launch.

## Tile folders

Archives can stay wherever they are, at any size, and still be on the map at every launch:

- **The Tiles folder.** Put `.pmtiles` files in `Tiles` in the data folder (`~/Library/Application Support/Terra/Tiles`, or `%LOCALAPPDATA%\dev.terra.desktop\Tiles` on Windows), or in folders inside it (up to 4 levels deep). The map scans the folder every time it opens or reloads, so new files show up under **Tile folders** in the basemap menu. Open **Folders → Show in Finder** (**Show in Explorer** on Windows) to get to it.
- **Your own folders.** **Folders → Choose…** opens the system folder picker, for a folder on an external drive, say. You can also type a path such as `~/Maps`, or `D:\Maps` on Windows. Added folders are scanned the same way, and **Remove** takes a folder off the list without touching its files.

The server reads each archive in place with range requests; nothing is copied. Hidden files and folders are skipped, linked folders aren't followed, and linked files are. A file that isn't a valid archive is listed under its folder with the reason. If a folder's drive isn't connected, the panel says so and the folder's archives come back when it is. The basemap you last chose, including a folder archive, reopens at the next launch.

Notes:

- The Tiles folder lives in the data folder rather than with the app. On macOS, `Terra.app` is code-signed, so adding files to it breaks its signature; on both platforms an update replaces the app's own files.
- Vector archives render with the Protomaps basemap style (schema v3), like the test archive. A vector archive with a different schema opens but draws little or nothing. Raster archives render as images.
- Each folder lists up to 200 archives.
- The watched folder is shared by everyone who signs in to Terra on that computer. Added folders belong to the account that added them.
- This is desktop only. On Laravel Cloud the feature is off (`TILE_FOLDERS_ENABLED` is unset), the panel is hidden and its routes answer `404`, because a path there would name a folder on the server.

The window can only show the app's own pages. Other web links, such as the map's attribution links, open in your default browser.

## Verify (PRD step 4 and the desktop acceptance checks)

Run these on each platform. On Windows, read `~/Library/Application Support/Terra` as `%LOCALAPPDATA%\dev.terra.desktop`, ⌘Q as closing the window, Finder as Explorer, and `pgrep -fl terra-server` as `tasklist | findstr terra-server`. To install, run the setup program instead of dragging to Applications.

| Check | How | Pass condition |
| --- | --- | --- |
| First launch | Open `Terra.app` from Applications, with no Vite or Cargo running | The starting page, then the sign-up page |
| Local account | Create an account | Lands on `/map`, signed in |
| Open locally | **Open PMTiles…** → `tests/fixtures/firenze.pmtiles` | "Viewing firenze.pmtiles (6 MB) from this device…" and Florence with street and place labels |
| Save | **Save to Terra** | "Saved firenze.pmtiles to Terra." and `archives/` in the data folder holds the file |
| Archive persists | Quit and reopen, then sign in | The map reopens on "Saved: firenze.pmtiles" |
| Server stops | Quit, then run `pgrep -fl terra-server` | No output |
| Cold launch offline | Quit, turn off Wi-Fi and any other network, relaunch | Sign in, the saved archive renders, and pan and zoom work |
| First run offline | While offline, move `~/Library/Application Support/Terra` aside and launch | Create an account, open and save the fixture, and it renders |
| Only local assets | Turn on Web Inspector (below) and watch the Network tab with the PMTiles source selected | Every request goes to `127.0.0.1` |
| Tiles folder | Quit, copy `tests/fixtures/firenze.pmtiles` into `~/Library/Application Support/Terra/Tiles`, relaunch | **Folders (1)**, and `firenze.pmtiles` under **Tile folders** renders Florence |
| Add a folder | **Folders → Choose…**, pick a folder holding an archive | "Added <folder>: 1 PMTiles archive." and its archive is listed |
| Show in Finder | **Folders → Show in Finder** on the Tiles folder | Finder (or Explorer) opens the folder |
| No console window (Windows) | Launch Terra | Only Terra's window opens; no black console window appears |
| Uninstall keeps data (Windows) | Uninstall from Settings → Apps without ticking "delete app data", then reinstall | The account and archives are still there |
| Folder archive persists | Select a folder archive, quit, relaunch, sign in | The map reopens on it |
| Folder offline | Turn off the network, relaunch | Folder archives render with requests only to `127.0.0.1` |
| Startup failure | Quit, replace `~/Library/Application Support/Terra` with an empty file of the same name, launch | "Terra couldn't create its data folder…" with **Try again**. Delete the file, click **Try again**, and the app starts. |

To inspect the WebView in a release build, run `defaults write dev.terra.desktop WebKitDeveloperExtras -bool true`. If that doesn't work, use `npm run desktop:dev`, where right-click → **Inspect Element** is available.

For step 5, record the commit, the macOS version and any WebView issues.

## Starting again

To reset the app, quit it and move its data folder (`~/Library/Application Support/Terra`, or `%LOCALAPPDATA%\dev.terra.desktop` on Windows) to the Trash or Recycle Bin. The next launch starts fresh with a new key, a new database and the sign-up page.

## Not yet verified

This revision was built and tested in a Linux container, where Tauri runs on WebKitGTK rather than WKWebView. There, the debug app:

- created the data folder, a private key file and the database
- started the server on a free loopback port and opened sign-up on the first launch, and sign-in after
- showed the failure page with a working **Try again**
- returned to the failure page when the server was killed
- stopped the server when the window closed, and when the app itself was killed

The open-locally, save and re-render flow was checked in Chromium against the server the desktop app started. A release `tauri build` also succeeded. Still to confirm on the M3 Pro:

- The macOS build itself, and the `.app` and `.dmg` layout: the sidecar at `Contents/MacOS/terra-server` and the server's files under `Contents/Resources/server`.
- WKWebView: the file picker, PMTiles reads from a local `File`, and MapLibre rendering.
- That ⌘Q stops the server, checked with `pgrep`.
- The macOS folder picker and **Show in Finder**. On Linux, the map page opened the native picker through its narrow permission, a folder was added with it, its archive rendered and reopened after a relaunch, and the Tiles folder was created and scanned.
- Gatekeeper behaviour for the ad-hoc signed build.

Windows has had less testing than macOS. The server and the desktop app cross-compile for Windows without warnings, and `npm run desktop:build:windows:cross` built the whole installer on Linux, which uses the same tools as the Mac. The installer has the app, the server and its files, and neither executable needs a DLL beyond what Windows 10 and 11 ship with. The server's SQLite URL handling was checked in the driver's source. Wine wouldn't run in the test container, so nothing has run on Windows yet. Still to confirm on a Windows machine, or with the workflow's Windows job:

- The installer build and a per-user install with no administrator prompt.
- That the server starts with no console window, and that closing the window stops it (`tasklist | findstr terra-server`). Killing the app through the input pipe was checked on Linux.
- WebView2: the file picker, local `File` reads, the folder picker, **Show in Explorer**, and rendering.
- The server's test suite on Windows (the workflow runs it).
- That uninstalling keeps `%LOCALAPPDATA%\dev.terra.desktop` unless the user asks to delete app data.
