#!/usr/bin/env bash
# Publishes the release files on GitHub, all or none. Safe to run again.
# Usage: VERSION=<version> publish-github.sh <directory from 'cargo xtask release-files'>
set -euo pipefail
cd "$1"

# Prints true for a draft, false for a public release, and nothing if there is none.
draft=$(gh release list --limit 1000 --json tagName,isDraft \
    --jq ".[] | select(.tagName == \"$VERSION\") | .isDraft")

if [[ $draft == false ]]; then
    echo "$VERSION is already public. Its files stay as they are."
    # If this run built the packages again, the other channels must still get the checksums of
    # the public files.
    gh release download "$VERSION" --pattern SHA256SUMS --output public-sums
    while read -r sum name; do
        public=$(awk -v name="$name" '$2 == name { print $1 }' public-sums)
        [[ -n $public ]] || { echo "::error::The public release has no $name" >&2; exit 1; }
        find channels -type f -exec sed -i "s/$sum/$public/g" {} +
    done < SHA256SUMS
    exit
fi

# A draft is what is left of a run that failed.
if [[ $draft == true ]]; then
    gh release delete "$VERSION" --yes
fi

mapfile -t files < <(find . -maxdepth 1 -type f)
gh release create "$VERSION" --draft --verify-tag --title "Nelix $VERSION" \
    --notes-file channels/notes.md "${files[@]}"

# Nobody sees the draft until every file arrived intact.
uploaded=$(mktemp -d)
gh release download "$VERSION" --dir "$uploaded"
(cd "$uploaded" && sha256sum --check --strict "$OLDPWD/SHA256SUMS")
gh release edit "$VERSION" --draft=false
echo "Published $VERSION"
