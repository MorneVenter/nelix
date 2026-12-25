#!/bin/sh
# Installs Nelix for the current user on Linux or macOS, or updates it:
#
#   curl -fsSL https://github.com/MorneVenter/nelix/releases/latest/download/install.sh | sh
#
# It puts Nelix in ~/.local/lib/nelix and links ~/.local/bin/nlx to it. Remove both to uninstall.
set -eu

# The release workflow fills this in.
version=@VERSION@
url=${NELIX_DOWNLOAD_URL:-https://github.com/MorneVenter/nelix/releases/download/$version}

lib=$HOME/.local/lib
app=$lib/nelix
link=$HOME/.local/bin/nlx

fail() {
    echo "Nelix was not installed: $*" >&2
    exit 1
}

download() {
    if command -v curl >/dev/null; then
        curl -fsSL --retry 3 -o "$2" "$1"
    elif command -v wget >/dev/null; then
        wget -qO "$2" "$1"
    else
        fail "it needs curl or wget to download files"
    fi || fail "could not download $1"
}

checksum() {
    if command -v sha256sum >/dev/null; then
        sha256sum "$1"
    else
        shasum -a 256 "$1"
    fi | cut -d ' ' -f 1
}

platform() {
    os=$(uname -s)
    arch=$(uname -m)
    case $os in
        Linux) os=linux ;;
        Darwin)
            os=macos
            # A terminal that runs in Rosetta reports an Intel processor.
            if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ]; then
                arch=arm64
            fi
            ;;
        *) fail "there is no package for $os" ;;
    esac
    case $arch in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) fail "there is no package for $arch processors" ;;
    esac
    echo "$arch-$os"
}

# In a function, so that nothing runs if the download of this script is cut off.
main() {
    platform=$(platform)
    name=nelix-$version-$platform
    if [ "${platform#*-}" = linux ] && ! command -v xz >/dev/null; then
        fail "it needs xz to unpack the download. Your package manager calls it xz or xz-utils"
    fi
    if [ -e "$link" ] || [ -L "$link" ]; then
        [ "$(readlink "$link")" = "$app/nlx" ] ||
            fail "$link already exists and is not from this script. Remove it first"
    fi
    if [ -e "$app" ] && [ ! -e "$app/nlx" ]; then
        fail "$app already exists and is not from this script. Remove it first"
    fi

    mkdir -p "$lib" "$(dirname "$link")"
    # Beside the final place, so that moving it there can't stop halfway.
    work=$(mktemp -d "$lib/nelix-install.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    trap 'exit 1' HUP INT TERM

    echo "Downloading Nelix $version for $platform"
    download "$url/SHA256SUMS" "$work/SHA256SUMS"
    download "$url/$name.tar.xz" "$work/$name.tar.xz"
    expected=$(sed -n "s/  $name\.tar\.xz\$//p" "$work/SHA256SUMS")
    [ -n "$expected" ] || fail "the list of checksums does not contain $name.tar.xz"
    [ "$(checksum "$work/$name.tar.xz")" = "$expected" ] ||
        fail "the download is damaged: its checksum is wrong"

    tar -xJf "$work/$name.tar.xz" -C "$work" || fail "could not unpack the download"
    "$work/$name/nlx" --version >/dev/null ||
        fail "it does not run on this system. On Linux it needs glibc 2.35 or newer"

    if [ -e "$app" ]; then
        mv "$app" "$work/old"
    fi
    mv "$work/$name" "$app"
    ln -sf "$app/nlx" "$link"

    echo "Installed Nelix $version. Start it with: nlx"
    case ":$PATH:" in
        *":$HOME/.local/bin:"*) ;;
        *) echo "First add ~/.local/bin to your PATH, or start it with: $link" ;;
    esac
}

main
