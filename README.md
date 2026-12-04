# Terra

Terra is a proof of concept: one [Laravel Rust](https://laravel.com/rust/docs) application that serves a hosted web app on Laravel Cloud and an offline macOS app packaged with Tauri, from the same source revision.

This revision covers build steps 1 and 2 of the PRD:

- Session sign-in with a minimal server-rendered form. Guests are redirected to `/login`.
- A protected MapLibre page at `/map` with one configured online raster source, pan and zoom, and a short error when that source is unavailable.
- Everything needed to deploy to Laravel Cloud and to verify sign-in and the archive storage there. See [docs/laravel-cloud.md](docs/laravel-cloud.md).

PMTiles import (step 3) and Tauri packaging (step 4) come next.

## Stack

| Part | Choice |
| --- | --- |
| Backend | `laravel-rust` 0.2.0 beta, pinned exactly in `Cargo.toml` |
| Rust | 1.100.1, pinned in `rust-toolchain.toml` (Laravel Rust needs 1.99+) |
| Database | PostgreSQL when hosted, SQLite on the desktop. Both drivers are compiled in, and `DATABASE_URL` picks one. |
| Views | Server-rendered Jinja templates in `resources/views` |
| Frontend | Vite 7, TypeScript and MapLibre GL JS 5, all bundled locally into `public/build` |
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

Sign in as `demo@terra.test` (or your `DEMO_USER_EMAIL`) and you land on the map.

## Commands

| Command | What it does |
| --- | --- |
| `terra migrate` | Creates the `users`, `sessions` and `cache` tables |
| `terra terra:demo-user [--email] [--password]` | Creates this environment's demo account, or resets its password. Reads `DEMO_USER_EMAIL` and `DEMO_USER_PASSWORD` by default. |
| `terra terra:storage-check [--keep]` | Writes, reads and deletes a probe file on the `archives` disk. With `--keep`, it leaves the probe so a later run can confirm it survived a redeploy. |
| `terra route:list` | Lists the routes |

Through Cargo, run them as `cargo run -- <command>`.

## Tests

```shell
cargo test
```

The tests use a SQLite database at `storage/testing.sqlite`. They cover the health route, guest redirects, sign-in, a rejected password, the map page and sign-out.

## Configuration

Everything that differs between the hosted and the desktop builds comes from the environment. `.env.example` lists every variable. The main ones:

| Variable | Hosted (Laravel Cloud) | Desktop (Tauri, step 4) |
| --- | --- | --- |
| `APP_KEY` | Set by Cloud for each environment | Generated on first launch, stored locally |
| `DATABASE_URL` | Cloud Postgres | `sqlite://…/Application Support/Terra/terra.sqlite?mode=rwc` |
| `SERVER_HOST` / `SERVER_PORT` | Set by Cloud | `127.0.0.1` and a free port Tauri picks |
| `ARCHIVE_PATH` | Not used: the `archives` bucket replaces the disk | `…/Application Support/Terra/archives` |
| `MAP_ONLINE_TILES` | A raster tile URL template | The same |

The default online source is OpenStreetMap's standard tile server. That's fine for light testing under the [OSM tile usage policy](https://operations.osmfoundation.org/policies/tiles/). Set `MAP_ONLINE_TILES` to another provider for anything heavier.
