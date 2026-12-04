# Terra for macOS

The desktop app is a [Tauri 2](https://v2.tauri.app) shell around the same Terra server that runs on Laravel Cloud, built from the same revision. It targets Apple silicon Macs running macOS 13 or later, and it uses the Mac's own WKWebView.

## What's where

| Path | What it is |
| --- | --- |
| `src-tauri/` | The Tauri app: starts the server, opens the map, stops the server on quit |
| `src-tauri/src/server.rs` | Prepares the data folder, key and database, then starts the server and waits for it |
| `src-tauri/ui/` | The page shown while the server starts, or when it can't |
| `scripts/prepare-sidecar.sh` | Builds the frontend and the server binary, and puts the binary where Tauri bundles it |
| `.github/workflows/desktop.yml` | Builds the app on a GitHub-hosted Mac, when you run it by hand |

## Build it on the Mac

Prerequisites: the Xcode Command Line Tools (`xcode-select --install`), [rustup](https://rustup.rs), and Node.js 22 or later.

```shell
npm ci
npm run desktop:build
```

`desktop:build` runs `tauri build --target aarch64-apple-darwin`. Before Tauri compiles the app, it runs `scripts/prepare-sidecar.sh`, which builds `public/build` and the release `terra` binary from the same checkout. The results:

- `src-tauri/target/aarch64-apple-darwin/release/bundle/macos/Terra.app`
- `src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/Terra_0.1.0_aarch64.dmg`

Drag `Terra.app` to Applications. The first build takes several minutes; later ones are faster.

To run it without bundling while you work on it, use `npm run desktop:dev`. That builds a debug server and opens the app from `src-tauri/target/debug`.

### Or build it on GitHub

In the repository's **Actions** tab, run **Desktop app (macOS)** on the branch or commit you want. It uploads `Terra-<commit>-aarch64.zip`, which holds `Terra.app`. The workflow only runs when you start it. On a private repository, macOS runner minutes count against your plan at a higher rate than Linux.

### Opening an unsigned app

The app is ad-hoc signed, not signed with a Developer ID or notarized, so Gatekeeper stops the first launch.

- **Built on the Mac:** it opens normally, because a local build isn't quarantined.
- **Downloaded (the zip from GitHub):** unzip it, move `Terra.app` to Applications, then run `xattr -dr com.apple.quarantine /Applications/Terra.app` once. Or open it, then choose **Open Anyway** in System Settings → Privacy & Security.

## How it starts and stops

1. The window opens on a "Starting the map server…" page.
2. The app creates `~/Library/Application Support/Terra/` if needed, with this layout:

   | Path | What it is |
   | --- | --- |
   | `app.key` | This installation's `APP_KEY`, generated on first launch by `terra key:generate --show` and readable only by you. It never leaves the Mac and is independent of the hosted key. |
   | `terra.sqlite` | Accounts, sessions and the saved-archive record |
   | `archives/` | Archives saved to Terra |
   | `Tiles/` | The watched tile folder: `.pmtiles` files put here appear on the map (see below) |
   | `logs/server.log` | The server's output. It rotates at 5 MB, keeping one older file. |

3. It runs `terra migrate --force`, then starts the server on `127.0.0.1` with a free port. The server gets only the variables below, and nothing from your shell, so a stray `DATABASE_URL` can't point it elsewhere.
4. Once `GET /up` answers `200`, the window opens `/register` on the first launch (there's no account yet) and `/map` after that.
5. When you quit (⌘Q, or close the window), the app sends the server `SIGTERM` and waits up to 5 seconds before killing it. If the app itself is killed, the server notices that its parent has gone and exits within a second or two.

If the server can't start, or stops while the app is open, the window shows what went wrong, the log's location and a **Try again** button.

| Variable | Desktop value |
| --- | --- |
| `APP_ENV` / `APP_DEBUG` | `production` / `false` |
| `APP_KEY` | From `app.key` |
| `APP_URL`, `SERVER_HOST`, `SERVER_PORT` | `http://127.0.0.1:<port>`, `127.0.0.1`, the free port |
| `APP_BASE_PATH` | `Terra.app/Contents/Resources/server`, which holds `public/` and `resources/views/` (read-only) |
| `DATABASE_URL` | `sqlite://…/Application%20Support/Terra/terra.sqlite?mode=rwc` |
| `ARCHIVE_PATH` | `…/Application Support/Terra/archives` |
| `SESSION_DRIVER`, `CACHE_STORE` | `database` |
| `REGISTRATION_ENABLED` | `true`: the first account is created in the app |
| `TILE_FOLDERS_ENABLED` / `TILE_FOLDER` | `true` / `…/Application Support/Terra/Tiles` |
| `TERRA_PARENT_PID` | The app's process id, for the exit watchdog |

## Accounts and maps on the desktop

- **Account:** on first launch, create an account on the sign-up page. It works with no network connection, and it exists only on this Mac.
- **Open PMTiles…:** reads the archive in place on the Mac. Any size works, nothing is copied, and the map shows it straight away. It lasts until you leave the map page or quit.
- **Save to Terra:** copies the open archive into `Application Support/Terra/archives` (up to 512 MB) so the map reopens on it at the next launch.

## Tile folders

Archives can stay wherever they are, at any size, and still be on the map at every launch:

- **The Tiles folder.** Put `.pmtiles` files in `~/Library/Application Support/Terra/Tiles`, or in folders inside it (up to 4 levels deep). The map scans the folder every time it opens or reloads, so new files show up under **Tile folders** in the basemap menu. Open **Folders → Show in Finder** to get to it.
- **Your own folders.** **Folders → Choose…** opens the macOS folder picker, for a folder on an external drive, say. You can also type a path such as `~/Maps`. Added folders are scanned the same way, and **Remove** takes a folder off the list without touching its files.

The server reads each archive in place with range requests; nothing is copied. Hidden files and folders are skipped, linked folders aren't followed, and linked files are. A file that isn't a valid archive is listed under its folder with the reason. If a folder's drive isn't connected, the panel says so and the folder's archives come back when it is. The basemap you last chose, including a folder archive, reopens at the next launch.

Notes:

- The Tiles folder lives in Application Support rather than inside `Terra.app`. The app is code-signed, so adding files to it breaks its signature, and an update replaces it.
- Vector archives render with the Protomaps basemap style (schema v3), like the test archive. A vector archive with a different schema opens but draws little or nothing. Raster archives render as images.
- Each folder lists up to 200 archives.
- The watched folder is shared by everyone who signs in on this Mac. Added folders belong to the account that added them.
- This is desktop only. On Laravel Cloud the feature is off (`TILE_FOLDERS_ENABLED` is unset), the panel is hidden and its routes answer `404`, because a path there would name a folder on the server.

The window can only show the app's own pages. Other web links, such as the map's attribution links, open in your default browser.

## Verify (PRD step 4 and the desktop acceptance checks)

| Check | How | Pass condition |
| --- | --- | --- |
| First launch | Open `Terra.app` from Applications, with no Vite or Cargo running | The starting page, then the sign-up page |
| Local account | Create an account | Lands on `/map`, signed in |
| Open locally | **Open PMTiles…** → `tests/fixtures/firenze.pmtiles` | "Viewing firenze.pmtiles (6 MB) from this device…" and Florence with street and place labels |
| Save | **Save to Terra** | "Saved firenze.pmtiles to Terra." and `archives/` in Application Support holds the file |
| Archive persists | Quit and reopen, then sign in | The map reopens on "Saved: firenze.pmtiles" |
| Server stops | Quit, then run `pgrep -fl terra-server` | No output |
| Cold launch offline | Quit, turn off Wi-Fi and any other network, relaunch | Sign in, the saved archive renders, and pan and zoom work |
| First run offline | While offline, move `~/Library/Application Support/Terra` aside and launch | Create an account, open and save the fixture, and it renders |
| Only local assets | Turn on Web Inspector (below) and watch the Network tab with the PMTiles source selected | Every request goes to `127.0.0.1` |
| Tiles folder | Quit, copy `tests/fixtures/firenze.pmtiles` into `~/Library/Application Support/Terra/Tiles`, relaunch | **Folders (1)**, and `firenze.pmtiles` under **Tile folders** renders Florence |
| Add a folder | **Folders → Choose…**, pick a folder holding an archive | "Added <folder>: 1 PMTiles archive." and its archive is listed |
| Show in Finder | **Folders → Show in Finder** on the Tiles folder | Finder opens the folder |
| Folder archive persists | Select a folder archive, quit, relaunch, sign in | The map reopens on it |
| Folder offline | Turn off the network, relaunch | Folder archives render with requests only to `127.0.0.1` |
| Startup failure | Quit, replace `~/Library/Application Support/Terra` with an empty file of the same name, launch | "Terra couldn't create its data folder…" with **Try again**. Delete the file, click **Try again**, and the app starts. |

To inspect the WebView in a release build, run `defaults write dev.terra.desktop WebKitDeveloperExtras -bool true`. If that doesn't work, use `npm run desktop:dev`, where right-click → **Inspect Element** is available.

For step 5, record the commit, the macOS version and any WebView issues.

## Starting again

To reset the app, quit it and move `~/Library/Application Support/Terra` to the Trash. The next launch starts fresh with a new key, a new database and the sign-up page.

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
