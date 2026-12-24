---
name: port-from-helix
description: Bring a fix or feature from upstream Helix into Nelix - finding the change, translating names, adapting it and crediting the source. Use when asked to port, backport, cherry-pick or sync something from Helix, or when a Nelix bug may already be fixed upstream.
---

# Port a change from Helix

Nelix is developed independently and isn't kept in sync with Helix. Port single changes that are worth having, never a whole branch, and never merge upstream.

## 1. Decide

- Does it fit the product direction in `CLAUDE.md` and the answers in `ROADMAP.md`?
- Does the bug exist here? Reproduce it first.
- Is it merged upstream? An open pull request is unreviewed: treat it as an idea and review every line.
- Has it already been brought over? Nelix split from Helix at commit `ffcec2e` (2026-11-20), so everything before it is included.

## 2. Get the change

```sh
git fetch https://github.com/helix-editor/helix master      # or pull/<number>/head
git log --oneline ffcec2e..FETCH_HEAD -- <helix path>
```

This leaves no remote behind. If network policy blocks the repository, ask the user for access or a patch. Don't rewrite the change from memory and call it a port.

## 3. Translate and apply

Don't use `git cherry-pick`. The paths differ, and it keeps the upstream author on the commit, which breaks the authorship rule in `CLAUDE.md`.

```sh
git show --format= --binary <commit> \
  | sed -e 's/helix/nelix/g' -e 's/Helix/Nelix/g' -e 's/HELIX/NELIX/g' -e 's/\bhx\b/nlx/g' \
  | git apply --reject
```

Resolve any `.rej` files by hand and delete them. Then check what `sed` got wrong:

- Links such as `github.com/helix-editor/helix` must keep the original name.
- Credits, license text and the `helix` theme name stay as they are.
- Themes from other projects live in `runtime/themes/third-party`.

## 4. Adapt

Read the whole diff as if you were reviewing it. Remove settings Nelix doesn't need, choose defaults for Nelix, and follow the rules in `.claude/rules`. Bring the upstream tests too, or write one.

## 5. Credit

- Commit as the current user, and name the source in the message as plain text: `Ported from Helix commit <hash>`. Don't use a link or `helix-editor/helix#123`, which posts a reference on the upstream project.
- Keep every copyright, license and author notice in the files. Helix and Nelix are both MPL-2.0; code that upstream took from elsewhere may have its own license.
