#!/usr/bin/env bash
# Opens a pull request with the manifests at winget's package list. Safe to run again.
# Usage: VERSION=<version> FORK_OWNER=<owner of a winget-pkgs fork> publish-winget.sh <manifests>
set -euo pipefail

list=microsoft/winget-pkgs
fork=$FORK_OWNER/winget-pkgs
folder=manifests/m/MorneVenter/Nelix
branch=nelix-$VERSION

if gh api "repos/$list/contents/$folder/$VERSION" --silent 2>/dev/null; then
    echo "winget already has $VERSION"
    exit
fi
open=$(gh api "repos/$list/pulls?state=open&head=$FORK_OWNER:$branch" --jq '.[0].html_url // ""')
if [[ -n $open ]]; then
    echo "There is already a pull request: $open"
    exit
fi

# The list is far too large to clone, so make the commit through the API.
parent=$(gh api "repos/$list/commits/master" --jq .sha)
base=$(gh api "repos/$list/git/commits/$parent" --jq .tree.sha)
tree=$(for file in "$1"/*.yaml; do
    jq -n --arg path "$folder/$VERSION/$(basename "$file")" --rawfile content "$file" \
        '{path: $path, mode: "100644", type: "blob", content: $content}'
done | jq -s --arg base "$base" '{base_tree: $base, tree: .}' |
    gh api "repos/$fork/git/trees" --input - --jq .sha)

kind="New version"
gh api "repos/$list/contents/$folder" --silent 2>/dev/null || kind="New package"
title="$kind: MorneVenter.Nelix version $VERSION"

commit=$(gh api "repos/$fork/git/commits" -f message="$title" -f tree="$tree" \
    -f "parents[]=$parent" --jq .sha)
# A branch without a pull request is what is left of a run that failed.
gh api -X DELETE "repos/$fork/git/refs/heads/$branch" --silent 2>/dev/null || true
gh api "repos/$fork/git/refs" -f ref="refs/heads/$branch" -f sha="$commit" --silent
gh api "repos/$list/pulls" -f title="$title" -f head="$FORK_OWNER:$branch" -f base=master \
    -f body="Release notes: https://github.com/$GITHUB_REPOSITORY/releases/tag/$VERSION" --jq .html_url
