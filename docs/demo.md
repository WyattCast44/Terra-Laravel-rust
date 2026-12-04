# Step 5: the side-by-side demo

This is the PRD's acceptance demo: the hosted app in a browser and the packaged desktop app next to it, built from the same source revision. Run it on the M3 Pro, then fill in the [record](#record) at the end, which the PRD asks for: the source revision, the macOS version, and any deployment or WebView issues.

Windows is now in scope too. Run checks 3 to 7 again on a Windows PC with the Windows installer from the same commit (see [On Windows](#on-windows)), and record it in the Windows column.

It takes about 30 minutes, plus build and deploy time.

## Before you start

1. **Pick one commit**, normally the latest on `main`, and make sure the checkout on the Mac has no uncommitted changes (`git status`).
2. **Deploy it to Laravel Cloud.** Note the deploy time and how long the build took.
3. **Build the desktop app from it:** `npm ci && npm run desktop:build`, then drag `Terra.app` to Applications. Or run the **Desktop app** workflow on that commit and install the macOS zip (see [docs/desktop.md](desktop.md#opening-an-unsigned-app)). Note the build time.
4. **Check both builds came from that commit.** Each shows its revision under the sign-in form and next to "Terra" on the map. Or run:

   ```shell
   sh scripts/demo-info.sh https://<your-environment>.laravel.cloud
   ```

   It prints the Mac's details, both revisions and whether they match, as Markdown for the record. A revision ending in `-modified` was built with uncommitted changes. `unknown` means the builder had no Git history: see [docs/laravel-cloud.md](laravel-cloud.md#the-source-revision).
5. **Have the fixtures ready:** `tests/fixtures/firenze.pmtiles` and `tests/fixtures/not-an-archive.pmtiles`.
6. **For the first-run check,** move any existing `~/Library/Application Support/Terra` aside, for example by renaming it `Terra.before-demo`.

## The checks

These follow the PRD's acceptance table in order. The last two are extras beyond the PRD.

### 1. Hosted sign-in and online map

1. In a private browser window, open `https://<your-environment>.laravel.cloud/map`. It redirects to `/login`.
2. Sign in with the hosted demo account.
3. Pan and zoom on the online basemap.

**Pass:** signed-out access to `/map` redirects, and the online map pans and zooms.

### 2. Hosted PMTiles

1. **Open PMTiles…** → `firenze.pmtiles`. The map shows Florence, and the network panel shows no upload.
2. **Save to Terra.** The selector shows "Saved: firenze.pmtiles".
3. Switch to **Online** and back, then pan and zoom within Florence.
4. Redeploy (or restart the environment), then sign in again.

**Pass:** the saved archive renders, its `/archives/…/file` reads are `206`, and it reopens after the redeploy.

### 3. Side by side

1. Put the browser and the desktop app next to each other.
2. In the desktop app (signed in locally, see check 5), show `firenze.pmtiles` from **Save to Terra** or the Tiles folder.
3. In both, zoom to the same place, for example the Ponte Vecchio at zoom 16.
4. Take one screenshot showing both windows and both revisions.

**Pass:** the same archive renders the same way in both, and the two revisions match.

### 4. Desktop cold launch offline

1. Quit Terra (⌘Q). `pgrep -fl terra-server` prints nothing.
2. Turn off Wi-Fi and any other network: Ethernet, iPhone hotspot, VPN.
3. Launch Terra from Applications. Don't run Vite or Cargo.
4. Sign in with the local account.
5. The map reopens on the archive. Pan and zoom, and check the street and place labels and the town dots.
6. With Web Inspector on ([docs/desktop.md](desktop.md#verify-prd-step-4-and-the-desktop-acceptance-checks)), the Network tab lists only `127.0.0.1` requests for the PMTiles source.

**Pass:** everything above works with the network off.

### 5. Desktop first run offline

1. With the network still off, and `~/Library/Application Support/Terra` moved aside, launch Terra.
2. Sign-up opens. Create the local account.
3. **Open PMTiles…** → `firenze.pmtiles`, then **Save to Terra**.
4. Quit Terra, then run `pgrep -fl terra-server`.

**Pass:** the account works offline, the fixture renders, and no `terra-server` process is left after quitting.

### 6. Tile folders (extra)

1. Copy `firenze.pmtiles` into `~/Library/Application Support/Terra/Tiles` (**Folders → Show in Finder**), then reload the map.
2. **Folders → Choose…** and pick a folder holding another archive.
3. Select a folder archive, quit, relaunch, and sign in.

**Pass:** both archives are listed, render, and the chosen one reopens after the relaunch.

### 7. Failure handling (extra)

1. Quit Terra. Replace `~/Library/Application Support/Terra` with an empty file of the same name, and launch.
2. The window says "Terra couldn't create its data folder…" with the log path.
3. Delete the file and click **Try again**.

**Pass:** the error is clear, and **Try again** recovers without relaunching.

Put the data folder from step 6 of "Before you start" back afterwards if you want your earlier data.

## On Windows

Build the installer from the same commit (`npm run desktop:build:windows:cross` on the Mac, `npm run desktop:build:windows` on Windows, or the workflow's Windows job), install it, then run checks 3 to 7. Translate as you go:

- The data folder is `%LOCALAPPDATA%\dev.terra.desktop`.
- Quit by closing the window.
- Check the server has stopped with `tasklist | findstr terra-server`; it should print nothing.
- **Show in Finder** reads **Show in Explorer**.
- To go offline, turn on Airplane mode.

Also check that no console window opens next to Terra.

`scripts/demo-info.sh` is for macOS. On Windows, gather the record's details in PowerShell instead:

```powershell
# Windows version and build
Get-ComputerInfo -Property OsName, OsVersion, OsBuildNumber
# WebView2 runtime version
(Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv
# The installed app's revision: find terra-server.exe, then ask it
$server = Get-ChildItem "$env:LOCALAPPDATA" -Recurse -Filter terra-server.exe -ErrorAction SilentlyContinue | Select-Object -First 1
& $server.FullName terra:about
# The hosted app's revision
((Invoke-WebRequest https://<your-environment>.laravel.cloud/login -UseBasicParsing).Content -split '"') -match '^[0-9a-f]{12}' | Select-Object -First 1
```

If the WebView2 line prints nothing, look under `HKCU:` instead of `HKLM:`, or in **Settings → Apps** for "Microsoft Edge WebView2 Runtime".

## What to watch for

These have only been checked in a Linux container so far:

- **WKWebView:** the file picker, reading a local `File` for **Open PMTiles…**, the macOS folder picker, **Show in Finder**, and MapLibre rendering.
- **The bundle:** the sidecar at `Contents/MacOS/terra-server`, and the server's files under `Contents/Resources/server`.
- **Gatekeeper:** first launch of the ad-hoc signed app.

On Laravel Cloud:

- the toolchain from `rust-toolchain.toml`
- the bucket's disk name
- the 6.6 MB upload through Cloud's edge
- `206` reads from the bucket
- whether the builder has Git history for the revision

## Record

Copy the output of `scripts/demo-info.sh` in under "Environment", then fill in the rest.

### Environment

| | |
| --- | --- |
| Date | |
| Source revision (both builds) | |
| Hosted URL | |
| Cloud deploy: when, build time | |
| Desktop build: how (local or workflow), build time | |
| macOS version | |
| Mac | M3 Pro MacBook Pro |
| WebKit version | |
| Windows version and build | |
| Windows PC | |
| WebView2 version | |

### Results

| Check | macOS | Windows | Notes |
| --- | --- | --- | --- |
| 1. Hosted sign-in and online map | | n/a | |
| 2. Hosted PMTiles | | n/a | |
| 3. Side by side | | | |
| 4. Desktop cold launch offline | | | |
| 5. Desktop first run offline | | | |
| 6. Tile folders | | | |
| 7. Failure handling | | | |

### Issues

| Area | What happened | Workaround or fix |
| --- | --- | --- |
| Deployment | | |
| WebView (WKWebView) | | |
| WebView (WebView2) | | |
| Windows installer | | |
| Other | | |

### Follow-ups

-
