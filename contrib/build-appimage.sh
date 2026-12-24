#!/usr/bin/env bash
# Builds an x86_64 AppImage from an nlx binary and the runtime directory.
# Usage: contrib/build-appimage.sh <nlx binary> <output file>
set -euo pipefail

binary=$(realpath "$1")
output=$(realpath "$2")
repo=$(realpath "$(dirname "$0")/..")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

app=$work/nelix.AppDir
mkdir -p "$app/usr/bin" "$app/usr/lib/nelix"
cp "$binary" "$app/usr/bin/nlx"
cp -r "$repo/runtime" "$app/usr/lib/nelix/runtime"
rm -rf "$app/usr/lib/nelix/runtime/grammars/sources"

cat > "$app/AppRun" <<'APPRUN'
#!/bin/sh
APPDIR="$(dirname "$(readlink -f "$0")")"
NELIX_RUNTIME="$APPDIR/usr/lib/nelix/runtime" exec "$APPDIR/usr/bin/nlx" "$@"
APPRUN
chmod 755 "$app/AppRun"

curl -fsSL --retry 3 -o "$work/linuxdeploy" \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
chmod +x "$work/linuxdeploy"

# Run without FUSE, which CI runners and containers don't have.
export APPIMAGE_EXTRACT_AND_RUN=1
export LDAI_OUTPUT=$output
export LDAI_UPDATE_INFORMATION="gh-releases-zsync|MorneVenter|nelix|latest|nelix-*-x86_64.AppImage.zsync"
# The .zsync file is written to the current directory.
cd "$(dirname "$output")"
"$work/linuxdeploy" --appdir "$app" \
    -d "$repo/contrib/Nelix.desktop" -i "$repo/contrib/nelix.png" --output appimage
