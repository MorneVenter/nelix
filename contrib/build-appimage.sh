#!/usr/bin/env bash
# Builds an AppImage for this computer's processor from an nlx binary and the runtime directory.
# Usage: contrib/build-appimage.sh <nlx binary> <output file>
set -euo pipefail

binary=$(realpath "$1")
output=$(realpath "$2")
repo=$(realpath "$(dirname "$0")/..")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

arch=$(uname -m)
case $arch in
    x86_64) checksum=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d ;;
    aarch64) checksum=620095110d693282b8ebeb244a95b5e911cf8f65f76c88b4b47d16ae6346fcff ;;
    *)
        echo "There is no linuxdeploy for $arch" >&2
        exit 1
        ;;
esac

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
    "https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-$arch.AppImage"
echo "$checksum  $work/linuxdeploy" | sha256sum --check --quiet
chmod +x "$work/linuxdeploy"

# Run without FUSE, which CI runners and containers don't have.
export APPIMAGE_EXTRACT_AND_RUN=1
export LDAI_OUTPUT=$output
export LDAI_UPDATE_INFORMATION="gh-releases-zsync|MorneVenter|nelix|latest|nelix-*-$arch-linux.AppImage.zsync"
# The .zsync file is written to the current directory.
cd "$(dirname "$output")"
"$work/linuxdeploy" --appdir "$app" \
    -d "$repo/contrib/Nelix.desktop" -i "$repo/contrib/nelix.png" --output appimage
