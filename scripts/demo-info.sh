#!/bin/sh
# Collects what the step 5 demo record needs, on the Mac running the demo:
# the macOS and WebKit versions, the installed app's revision and signature,
# the hosted app's revision, and whether the two match. Prints Markdown to
# paste into docs/demo.md. It reads only; it changes nothing.
#
# Usage: sh scripts/demo-info.sh [hosted URL] [path to Terra.app]
#   e.g. sh scripts/demo-info.sh https://terra-main.laravel.cloud
set -u

hosted="${1:-}"
app="${2:-/Applications/Terra.app}"
data="$HOME/Library/Application Support/Terra"

plist() { /usr/libexec/PlistBuddy -c "Print :$2" "$1" 2>/dev/null || echo "unknown"; }

echo "## Mac"
echo
echo "| | |"
echo "| --- | --- |"
echo "| macOS | $(sw_vers -productVersion 2>/dev/null) ($(sw_vers -buildVersion 2>/dev/null)) |"
echo "| Model | $(sysctl -n hw.model 2>/dev/null) |"
echo "| Chip | $(sysctl -n machdep.cpu.brand_string 2>/dev/null) |"
echo "| WebKit (used by WKWebView) | $(plist /System/Library/Frameworks/WebKit.framework/Resources/Info.plist CFBundleVersion) |"
echo "| Safari | $(plist /Applications/Safari.app/Contents/Info.plist CFBundleShortVersionString) |"
echo

echo "## Desktop app"
echo
desktop_revision="not found"
if [ -d "$app" ]; then
    echo "- App: \`$app\`, version $(plist "$app/Contents/Info.plist" CFBundleShortVersionString)"
    signature=$(codesign -dv "$app" 2>&1 | sed -n 's/^Signature=//p')
    echo "- Signature: ${signature:-none reported}"
    if [ -x "$app/Contents/MacOS/terra-server" ]; then
        echo
        echo '```text'
        about=$(env -i HOME="$HOME" PATH="$PATH" "$app/Contents/MacOS/terra-server" terra:about 2>&1)
        echo "$about"
        echo '```'
        desktop_revision=$(echo "$about" | awk '/^Revision/ { print $2 }')
    else
        echo "- The bundled server is missing at \`Contents/MacOS/terra-server\`."
    fi
else
    echo "- No app at \`$app\`. Pass its path as the second argument."
fi

running=$(pgrep -fl terra-server 2>/dev/null)
echo
echo "- Server process now: ${running:-none running}"
if [ -d "$data" ]; then
    archives=$(find "$data/archives" -type f 2>/dev/null | wc -l | tr -d ' ')
    tiles=$(find "$data/Tiles" -type f -iname '*.pmtiles' 2>/dev/null | wc -l | tr -d ' ')
    echo "- Data folder: \`$data\` (saved archives: $archives, .pmtiles in Tiles: $tiles)"
    last=$(grep -- '--- Terra' "$data/logs/server.log" 2>/dev/null | tail -1)
    echo "- Last server start in the log: \`${last:-none}\`"
else
    echo "- No data folder yet: the app hasn't been launched, or it was moved aside."
fi
echo

hosted_revision=""
if [ -n "$hosted" ]; then
    hosted="${hosted%/}"
    echo "## Hosted app"
    echo
    up=$(curl -s -o /dev/null -w '%{http_code}' --max-time 15 "$hosted/up")
    hosted_revision=$(curl -s --max-time 15 "$hosted/login" \
        | sed -n 's/.*name="terra-revision" content="\([^"]*\)".*/\1/p' | head -1)
    echo "- URL: $hosted"
    echo "- \`GET /up\`: $up"
    echo "- Revision: ${hosted_revision:-not found on /login}"
    echo
fi

echo "## Revisions"
echo
if [ -d .git ] || git rev-parse --git-dir >/dev/null 2>&1; then
    echo "- This checkout: $(git rev-parse --short=12 HEAD 2>/dev/null)"
fi
echo "- Desktop: $desktop_revision"
if [ -n "$hosted" ]; then
    echo "- Hosted: ${hosted_revision:-unknown}"
    if [ -n "$hosted_revision" ] && [ "$hosted_revision" = "$desktop_revision" ]; then
        case "$desktop_revision" in
            unknown | *-modified) echo "- **Same string, but not a clean commit.** Rebuild both from a committed checkout." ;;
            *) echo "- **Match**: both builds come from $desktop_revision." ;;
        esac
    else
        echo "- **They differ.** Deploy and build the same commit before the side-by-side check."
    fi
fi
