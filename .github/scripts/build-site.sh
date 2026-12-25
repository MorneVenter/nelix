#!/usr/bin/env bash
# Puts the whole documentation site in a folder: the pages of the latest release at its root and
# those of this checkout in master/. Before the first release, both are those of this checkout.
#
# Usage: build-site.sh <folder> [<tag of the latest release>]
set -euo pipefail

site=$1
release=${2:-}
base=/nelix/

build() { # <repository> <folder> <address>
  MDBOOK_OUTPUT__HTML__SITE_URL=$3 mdbook build "$1/book" --dest-dir "$(realpath -m "$2")"
}

cd "$(dirname "$0")/../.."
mkdir "$site"

if [[ -n $release ]]; then
  source=$(mktemp -d)
  git archive "$release" book | tar -x -C "$source"
  build "$source" "$site" "$base"
  printf '"%s"\n' "$release" > "$site/release.json"
else
  build . "$site" "$base"
  echo null > "$site/release.json"
fi

build . "$site/master" "${base}master/"
