# Terra

Terra is a proof of concept: one [Laravel Rust](https://laravel.com/rust/docs) application that serves a hosted web app on Laravel Cloud and offline desktop apps for macOS and Windows packaged with Tauri, all from the same source revision. Windows was added to the proof of concept's scope after the PRD.

This revision covers build steps 1 to 4 of the PRD, and prepares step 5:

- Session sign-in with a minimal server-rendered form. Guests are redirected to `/login`.
- A protected MapLibre page at `/map` with a basemap selector: one configured online raster source, a PMTiles file opened from the user's device, and the archive they saved to Terra. When the online source is unavailable, the page shows a short error and the PMTiles sources stay selectable.
- **Open PMTiles…** reads an archive in place in the browser, with `File.slice` range reads, so a tileset of any size shows on the map without being uploaded. It lasts until the user leaves the page.
- **Save to Terra** is an explicit opt-in that uploads the open archive (up to 512 MB). The server checks the archive's header before storing anything, so an invalid file is rejected and the previous archive and selection are kept. Each user keeps one saved archive, and their basemap choice is restored after a restart or redeploy.
- On the desktop, PMTiles archives in folders are read in place: drop files into the watched `Tiles` folder, or add folders with the native folder picker, and they're in the basemap menu at the next launch or reload. Off on the hosted app. See [docs/desktop.md](docs/desktop.md#tile-folders).
- Saved archive reads go through an authenticated route that answers HTTP range requests (`206 Partial Content`), so opening a map reads only the directory and tiles it needs.
- The vector style's glyphs and sprites are served from `public/map-assets`. Opened or saved, an archive renders with no external requests.
- Everything needed to deploy to Laravel Cloud and to verify sign-in, storage and PMTiles there. See [docs/laravel-cloud.md](docs/laravel-cloud.md).

- Each build shows the commit it came from (under the sign-in form, next to "Terra" on the map, and from `terra terra:about`), so the hosted and desktop apps can be matched. [docs/demo.md](docs/demo.md) is the step 5 runbook and record sheet, and `scripts/demo-info.sh` gathers the Mac's details and compares the two revisions.
- A Tauri 2 desktop app for Apple silicon Macs and x64 Windows that bundles the same server as a sidecar, starts it on a free loopback port, keeps its data in the user's local app data folder, and stops it on quit. See [docs/desktop.md](docs/desktop.md).

## Stack

| Part | Choice |
| --- | --- |
| Backend | `laravel-rust` 0.2.0 beta, pinned exactly in `Cargo.toml` |
| Rust | 1.100.1, pinned in `rust-toolchain.toml` (Laravel Rust needs 1.99+) |
| Database | Whatever Laravel Cloud attaches (MySQL or PostgreSQL) when hosted, SQLite on the desktop. All three drivers are compiled in, and `DATABASE_URL` picks one. |
| Views | Server-rendered Jinja templates in `resources/views` |
| Frontend | Vite 7, TypeScript, MapLibre GL JS 5 and `pmtiles` 4, all bundled locally into `public/build` |
| PMTiles style | `protomaps-themes-base` 3.1.0 (light), which matches the fixture's basemap schema v3, with glyphs and sprites in `public/map-assets` |
| Desktop | Tauri 2, with WKWebView on macOS and WebView2 on Windows. The server runs as a sidecar (`src-tauri/`) |
| Archives | The `archives` disk: a local directory (`ARCHIVE_PATH`), or a Laravel Cloud bucket named `archives` |

The starter app usually comes with Inertia and React. This proof of concept leaves them out: the sign-in page is a plain form, and the map is one TypeScript entry point. That keeps the offline bundle small and has no CDN dependencies.

## Local development

Prerequisites: rustup, and Node.js 22 or later.

```shell
cp .env.example .env
cargo run -- key:generate --show        # paste the value into APP_KEY in .env
npm install
npm run build                           # or `npm run dev` for hot reload
cargo run -- migrate
cargo run -- terra:demo-user --password 'choose-a-password'
cargo run                               # serves http://127.0.0.1:8000
```

Sign in as `demo@terra.test` (or your `DEMO_USER_EMAIL`), or create an account at `/register`. Either way you land on the map.

## The test archive

`tests/fixtures/firenze.pmtiles` is the known-good archive both builds use: a 6.6 MB Protomaps basemap extract of Florence (vector tiles, zoom 0–15). Sign in, choose it under **Open PMTiles…**, and the map switches to it without uploading anything. Choose **Save to Terra** to keep it for next time. [tests/fixtures/README.md](tests/fixtures/README.md) gives its source and license.

The archive uses Protomaps basemap schema v3, so the map renders it with the v3 style. That style draws labels, roads, buildings, land use and water, and only one icon (the town dot). POI icons would need a schema v4 archive and the current `@protomaps/basemaps` style, with its v4 sprites.

## Commands

| Command | What it does |
| --- | --- |
| `terra migrate` | Creates the `users`, `sessions` and `cache` tables |
| `terra terra:demo-user [--email] [--password]` | Creates this environment's demo account, or resets its password. Reads `DEMO_USER_EMAIL` and `DEMO_USER_PASSWORD` by default. |
| `terra terra:about` | Prints the build's source revision, environment, database driver, archive storage and tile folder setting, without secrets |
| `terra terra:storage-check [--keep]` | Writes, reads and deletes a probe file on the `archives` disk. With `--keep`, it leaves the probe so a later run can confirm it survived a redeploy. |
| `terra route:list` | Lists the routes |

Through Cargo, run them as `cargo run -- <command>`.

## Desktop app

Build the apps with:

```shell
npm ci
npm run desktop:build:mac        # on an Apple silicon Mac: Terra.app and a .dmg
npm run desktop:build:windows    # on x64 Windows: a per-user installer
npm run desktop:build:windows:cross  # the same installer, built on the Mac
npm run desktop:dev              # or run it unbundled while working on it
```

The Mac can build both; the Windows installer needs a one-time setup ([docs/desktop.md](docs/desktop.md#build-the-windows-installer-on-the-mac)). The **Desktop app** workflow in GitHub Actions can also build both from any commit. [docs/desktop.md](docs/desktop.md) covers prerequisites, how the app starts and stops, where it keeps data, opening the unsigned builds, and the verification checklist.

## Tests

```shell
cargo test
```

The server tests use a SQLite database at `storage/testing.sqlite` and a fake `archives` disk. They cover:

- sign-in: the health route, guest redirects, sign-in, a rejected password, the map page and sign-out
- registration: the sign-up link, creating an account and signing in with it later, a taken email, short and mismatched passwords, and `REGISTRATION_ENABLED=false` returning `404`
- PMTiles: saving the fixture, the opt-in save button and upload limit on the map page, rejecting an invalid file while keeping the previous selection, replacing an archive, `206` range reads, other users' archives returning `404`, and remembering the chosen source
- tile folders: off unless enabled, scanning the watched folder (nested, hidden and invalid files), range reads by id, adding folders by path with validation, other users' folders returning `404`, removing a folder, and remembering a folder archive as the basemap
- the header validator's unit tests and the folder id's unit tests

## Configuration

Everything that differs between the hosted and the desktop builds comes from the environment. `.env.example` lists every variable. The main ones:

The desktop data folder is `~/Library/Application Support/Terra` on macOS and `%LOCALAPPDATA%\dev.terra.desktop` on Windows.

| Variable | Hosted (Laravel Cloud) | Desktop (Tauri) |
| --- | --- | --- |
| `APP_KEY` | Set by Cloud for each environment | Generated on first launch, stored as `app.key` in the data folder |
| `DATABASE_URL` | The database Cloud attaches (MySQL or Postgres) | `terra.sqlite` in the data folder |
| `SERVER_HOST` / `SERVER_PORT` | Set by Cloud | `127.0.0.1` and a free port the app picks at launch |
| `ARCHIVE_PATH` | Not used: the `archives` bucket replaces the disk | `archives` in the data folder |
| `MAP_ONLINE_TILES` | A raster tile URL template | The same |
| `REGISTRATION_ENABLED` | `true` for open sign-ups, `false` to close them | `true` |
| `TILE_FOLDERS_ENABLED` / `TILE_FOLDER` | Unset (off) | `true` / `Tiles` in the data folder |

The default online source is OpenStreetMap's standard tile server. That's fine for light testing under the [OSM tile usage policy](https://operations.osmfoundation.org/policies/tiles/). Set `MAP_ONLINE_TILES` to another provider for anything heavier.

### Registration

Anyone can create an account at `/register` unless `REGISTRATION_ENABLED=false`, which removes the page and the link to it. Passwords need at least 8 characters. Sign-ups are limited to 5 per hour from one IP address. Accounts belong to one environment: a hosted account doesn't exist in the desktop app, and the other way round.
