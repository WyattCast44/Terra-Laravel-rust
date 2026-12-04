#!/bin/sh
# Builds what the desktop bundle packages from this revision: the frontend
# assets in public/build and the Terra server binary, copied to
# src-tauri/binaries/terra-server-<target> where Tauri expects its sidecar.
#
# Tauri runs this before `tauri dev` (debug) and `tauri build` (release), and
# passes the target triple in TAURI_ENV_TARGET_TRIPLE.
#
# Usage: sh scripts/prepare-sidecar.sh [debug|release]
set -eu

cd "$(dirname "$0")/.."

profile="${1:-release}"
target="${TAURI_ENV_TARGET_TRIPLE:-$(rustc -vV | sed -n 's/^host: //p')}"

# A leftover hot file would point the packaged pages at a Vite dev server.
rm -f public/hot
npm run build

if [ "$profile" = release ]; then
    cargo build --release --locked --bin terra --target "$target"
else
    cargo build --locked --bin terra --target "$target"
fi

mkdir -p src-tauri/binaries
suffix=""
case "$target" in *windows*) suffix=".exe" ;; esac
cp "target/$target/$profile/terra$suffix" "src-tauri/binaries/terra-server-$target$suffix"

echo "Prepared terra-server-$target ($profile) and public/build."
