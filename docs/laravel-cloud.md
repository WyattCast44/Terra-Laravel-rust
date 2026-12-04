# Deploying Terra to Laravel Cloud

This is step 2 of the PRD: deploy the minimal app early, then verify sign-in and the persistent storage configuration before investing in desktop packaging.

## 1. Create the application

1. In Laravel Cloud, create an application from the `WyattCast44/terra-laravel-rust` repository, on the `main` branch.
2. Cloud detects Laravel Rust from `Cargo.toml`. The binary is named `terra`.
3. Attach a database to the environment. MySQL and Postgres both work: the build compiles the `database-mysql`, `database-postgres` and `database-sqlite` drivers.
4. Attach a **private** object storage bucket, and give its disk the name **`archives`**. Laravel registers it under that name, which replaces the local `archives` disk.

## 2. Build and deploy commands

Build commands:

```shell
cargo build --release
npm ci && npm run build
```

Deploy commands:

```shell
terra migrate --force
terra terra:demo-user
```

`terra:demo-user` is safe to run on every deploy: it creates the account or resets its password from the environment variables below.

## 3. Environment variables

Cloud sets `APP_KEY`, the listen address and the database connection. Add these:

```ini
APP_ENV=production
APP_DEBUG=false
APP_URL=https://<your-environment>.laravel.cloud
SESSION_DRIVER=database
CACHE_STORE=database
DEMO_USER_EMAIL=demo@terra.test
DEMO_USER_PASSWORD=<a hosted-only password>
REGISTRATION_ENABLED=true
```

With `REGISTRATION_ENABLED=true`, anyone who finds the URL can create an account and upload archives of up to 512 MB. Set it to `false` once the people who need accounts have them.

Let Cloud set the database connection. If it injects the settings under other names, set `DATABASE_URL` to the database's connection URL (`mysql://…` or `postgres://…`). The URL's scheme picks the driver. Don't copy `DB_CONNECTION=sqlite` from `.env.example`.

Keep the hosted `APP_KEY` and demo password separate from the desktop ones.

<a name="the-source-revision"></a>
### The source revision

Each build records the commit it came from, from `git rev-parse` at build time. The sign-in page and the map show it, and `terra terra:about` prints it. The step 5 demo uses it to confirm the hosted and desktop apps come from the same commit.

If the hosted pages show `unknown`, Cloud's builder had no Git history. Set the revision in the build command instead, using the commit Cloud is deploying:

```shell
TERRA_REVISION=<commit> cargo build --release
```

If Cloud exposes the deploying commit as a build variable, use that in place of `<commit>`. I haven't confirmed whether it does or what the variable is called.

## 4. Verify

| Check | How | Pass condition |
| --- | --- | --- |
| Health | `GET /up` | `200` |
| Revision | Open `/login`, or run `terra terra:about` from Cloud's command runner | The commit you deployed, not `unknown` |
| Guests are kept out | Open `/map` in a private window | Redirects to `/login` |
| Sign-in | Sign in with the demo account | Lands on `/map` with the online basemap; pan and zoom work |
| Registration | Open **Create an account** from the sign-in page and sign up | Lands on `/map` signed in as the new account |
| Wrong password | Sign in with a bad password | "These credentials do not match our records." |
| Sign-out | Click **Sign out**, then open `/map` | Redirects to `/login` |
| Storage works | Run `terra terra:storage-check --keep` from Cloud's command runner | "The archives disk works." |
| Storage persists | Redeploy, then run `terra terra:storage-check --keep` again | "Found a probe from an earlier run" |
| Open locally | On `/map`, **Open PMTiles…** → `tests/fixtures/firenze.pmtiles` | The map frames Florence with street and place labels, and the network panel shows no upload |
| Save | Click **Save to Terra** | "Saved firenze.pmtiles to Terra." and the selector shows "Saved: firenze.pmtiles" |
| Invalid archive | **Open PMTiles…** → `tests/fixtures/not-an-archive.pmtiles` | "…isn’t a PMTiles archive Terra can read. The map hasn’t changed." |
| Range reads | In the browser's network panel, watch the `/archives/{id}/file` requests | Every response is `206 Partial Content` with a `Content-Range` header |
| Archive persists | Redeploy, then sign in again | The map reopens on the PMTiles archive |
| Local style assets | In the network panel, with the PMTiles source selected | Fonts and sprites load from `/map-assets` on the app's own host |

Record the deployed commit, the build time, and any build or runtime issues. The PRD asks for them in step 5.

## Not yet verified

This revision was built and tested without access to Laravel Cloud. The release build, migrations, demo account, storage check and browser sign-in flow were run locally against PostgreSQL 16 in production mode. These Cloud-specific points still need confirming on the first deploy:

- That Cloud's Rust builder honours `rust-toolchain.toml` (1.100.1). Laravel Rust needs 1.99 or later.
- The database variable names Cloud injects for an attached Postgres database.
- Whether Cloud's builder has Git history, so the pages show the commit rather than `unknown`.
- That the bucket's disk name in the dashboard registers as `archives`.
- That Cloud's edge accepts the 6.6 MB upload when saving. The app allows archives up to 512 MB, but a proxy in front of it may set a lower limit.
- That range reads from the Cloud bucket return `206` through the app, as they do from a local disk.

## Deploy history

| Date | Result |
| --- | --- |
| 2026-12-04 | The first deploy failed: "Laravel Rust needs the [database-mysql] feature to connect to the attached database." Fixed by compiling in the `database-mysql` driver. Migrations, the demo account and the PMTiles import were then checked locally against MySQL 8.0. |
