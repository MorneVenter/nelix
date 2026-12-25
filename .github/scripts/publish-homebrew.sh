#!/usr/bin/env bash
# Puts the formula in a checkout of the Homebrew tap and pushes it. Safe to run again.
# Usage: VERSION=<version> publish-homebrew.sh <formula> <tap checkout>
set -euo pipefail

formula=$(realpath "$1")
# The person who wrote the released commit is also the author in the tap.
name=$(git log -1 --format=%an)
email=$(git log -1 --format=%ae)
cd "$2"

current=$(sed -n 's/^  version "\(.*\)"$/\1/p' Formula/nelix.rb 2>/dev/null || true)
if [[ $(printf '%s\n' "$current" "$VERSION" | sort --version-sort | tail -1) != "$VERSION" ]]; then
    echo "The tap already has $current, which is newer than $VERSION"
    exit
fi

mkdir -p Formula
cp "$formula" Formula/nelix.rb
git add Formula/nelix.rb
if git diff --cached --quiet; then
    echo "The tap already has this formula"
    exit
fi
git -c user.name="$name" -c user.email="$email" commit --message "Update Nelix to $VERSION"
git push
