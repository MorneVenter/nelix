# Nelix roadmap

This is the plan for Nelix's next major features: what we will build, in what
order, and how we will know each part is finished.

**Status:** draft. Work starts once the [decisions](#decisions) are answered.
**Last updated:** 2026-12-24

| Milestone | Outcome | Depends on | Status |
| --- | --- | --- | --- |
| [M1: Stabilize and modernize](#m1-stabilize-and-modernize) | A clean, fast, current base to build on | None | Not started |
| [M2: Code folding](#m2-code-folding) | Collapse and expand code in any supported language | M1 | Not started |
| [M3: Automatic file reload](#m3-automatic-file-reload) | Buffers follow changes made on disk, without losing edits | M1 | Not started |
| [M4: File tree](#m4-file-tree) | A sidebar for browsing and managing files | M1, M3 | Not started |
| [M5: Settings and language tools](#m5-settings-and-language-tools) | Everything configured from inside the editor, with no hand-written config | M1 | Not started |
| [M6: To be decided](#m6-to-be-decided) | See [D1](#general) | None | Blocked on D1 |

## How to use this document

- Steps are numbered `milestone.stage.step`. Use the number in branch names and
  pull request titles, for example `M3.2.1: reload unmodified buffers`.
- Tick a step when its pull request is merged into `master`, and record the
  details beneath it:

  ```markdown
  - [x] **3.2.1** Reload unmodified buffers when their file changes.
    - Completed: 2027-03-14 in #42
    - Notes: anything a later reader needs, such as a change of approach
  ```

- A milestone is done when all of its steps are ticked and its "Done when" list
  holds. Then update its status in the table above.
- If the scope changes, edit the step and say why in its notes.

Every step must also meet these standards before it is ticked:

- It has tests, including an integration test for any change in editor behavior.
- CI passes on Linux, macOS and Windows.
- The book, generated docs and `CHANGELOG.md` are updated where users are affected.
- New features work without configuration. A setting is added only when people
  have a real reason to differ.

## Decisions

Each question has a recommendation. Write the choice in the **Answer** column;
"Yes" accepts the recommendation. The milestone steps below assume the
recommendations, so a different answer means updating the steps it affects.

**Answer first:** D1, D2 and D3. D1 decides what M6 is, and D2 and D3 hold up M1.

### General

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D1 | Code folding was listed as both M2 and M6. What should M6 be? | Keep folding as M2 and make M6 **session persistence**: reopen files, splits, cursor positions and folds where you left off. The other candidates are side-by-side diffs and an integrated terminal. | |
| D2 | `26.12` is still unreleased. Does it ship before M1? | Yes. Release it now, so M1 has a published version to compare against and fall back to. | |

### M1 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D3 | `CONTRIBUTING.md` keeps the minimum Rust version low by following Firefox, which conflicts with using the latest tooling. Which wins? | Follow the latest stable Rust and change the policy. The cost is that distributions with an older Rust can't build Nelix from their own packages. | |
| D4 | Should we move to `ropey` 2.0, the library that stores text, while it is still in beta? | No. Stay on 1.6 and revisit when 2.0 is stable. It touches almost every crate. | |
| D5 | May M1 change how the editor behaves? | Only to fix bugs. Default keys, commands and config stay the same. | |
| D6 | What counts as fast enough? | On an ordinary laptop: opens in under 50 ms, 99% of key presses drawn within 16 ms, and a 200 MB file stays editable. Confirm once 1.1.2 has real measurements. | |

### M2 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D7 | What decides where code can fold? | Tree-sitter queries, falling back to indentation for languages without one. Leave out language server folding, so folds are the same with or without a server. | |
| D8 | Which keys? | Under the existing `z` view menu, where these are free: `zf` toggle, `zF` fold all, `zO` open all. | |
| D9 | What happens when a cursor, search result or jump lands inside a fold? | The fold opens. Moving up or down steps over a closed fold, and editing a selection that spans one affects the hidden text too. | |

### M3 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D10 | What happens when a file changes on disk and the buffer has unsaved edits? | Never overwrite the edits. Mark the buffer as conflicted and offer: reload from disk, keep mine, or compare. | |
| D11 | Should automatic reload be a setting? | No. It is always on, because it never discards edits and a reload can be undone. | |
| D12 | What happens when an open file is deleted on disk? | Keep the buffer open and mark it as deleted. Saving recreates the file. | |

### M4 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D13 | `Space e` already opens a picker-style file explorer. What happens to it? | `Space e` opens the tree instead. The picker stays on `Space .`, which opens it at the current file's folder. | |
| D14 | Does deleting a file move it to the trash or remove it permanently? | Trash by default, with a separate key and confirmation for permanent deletion. Where there is no trash, such as over SSH, ask before deleting permanently. | |
| D15 | What does the tree show? | One root, the workspace, on the left. Hidden and git-ignored files are dimmed, with a key to hide them. | |

### M5 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D16 | Does "all settings" include themes and key bindings? | Yes to both. Otherwise people still have to edit files by hand. | |
| D17 | Where are settings stored? | In the current `config.toml` and `languages.toml`. The menu writes them and keeps comments and hand edits, so existing setups and dotfiles keep working. | |
| D18 | Where do downloaded tools go? | Nelix's data folder, `~/.local/share/nelix/tools` on Linux, rather than a new dot folder in the home directory. It shouldn't be a cache folder, because cleanup programs would delete installed tools. | |
| D19 | Many servers need another program to run, such as Node.js, Python or Java. Who provides it? | Nelix downloads its own private Node.js and Python when a tool needs them. Language toolchains such as Rust, Go, Java and .NET must already be installed, and the menu says so if one is missing. | |
| D20 | Which languages are supported at launch? Nelix configures servers for 186, and each needs tested install steps on every platform. | Start with 15: Rust, Python, TypeScript, JavaScript, Go, C, C++, Java, C#, Lua, Bash, HTML, CSS, JSON and YAML. Add more in batches. The others keep working as they do today. | |
| D21 | Where does the list of installable tools come from? | A list we maintain in this repository, with a fixed version and checksum per platform. It updates with each Nelix release. | |
| D22 | Nelix has no way to run linters that aren't language servers. Do we build one? | Not at first. Support linters that act as language servers, such as Ruff, Biome and golangci-lint through its wrapper. | |
| D23 | When may Nelix download something? | Only after the person activates a language or accepts an update. Opening a file may offer to set up its language, but never downloads on its own. | |
| D24 | Which copy runs if a tool is also installed on the system? | A command set by the user, then the copy Nelix installed, then the system's. | |

## Risks

| Risk | Affects | Plan |
| --- | --- | --- |
| Folding changes how text positions map to the screen, which scrolling, cursor movement, mouse clicks and gutters all rely on. | M2 | Clean up and test that code in M1 (1.5.1) before starting. |
| Only 39 of the 341 bundled query folders define folds. Of the D20 languages, only Lua has them. | M2 | Write queries for the D20 languages first and use indentation for the rest. |
| File change notifications are unreliable on network drives, in some containers and for very large folders. | M3, M4 | Fall back to checking open files when the terminal regains focus and at intervals. |
| Downloading and running programs is a security risk. | M5 | Verify checksums, use HTTPS only, and require activation. Workspace trust still decides whether a server may start. |
| Prebuilt tools often don't run on NixOS or Alpine Linux, and some have no Windows on Arm build. | M5 | Record supported platforms per tool. Where there is no build, explain that and use the system's copy. |
| Some tools have licenses that restrict use or redistribution. | M5 | Download from the original publisher, never rehost, and review the license before listing a tool. |
| CI depends on GitHub's macOS runners. The latest `master` build failed because none was available. | All | Re-run failed jobs, and treat repeated shortages as a CI issue under 1.2.3. |

## M1: Stabilize and modernize

**Goal:** a clean, stable, current and well-tested base for the milestones that follow.

**Where we are now**

| Item | Current | Latest stable |
| --- | --- | --- |
| Rust | 1.90 | 1.100.1 |
| Rust edition | 2021 (`nelix-lsp-types` uses 2018) | 2024 or newer |
| `gix` (git support) | 0.85 | 0.91 |
| `termina` (terminal, Linux and macOS) | 0.3 | 0.4 |
| `crossterm` (terminal, Windows) | 0.28 | 0.29 |
| `unicode-width` (character widths) | Pinned to 0.1.12 | 0.2.3 |
| `ropey` (text storage) | 1.6.1 | 1.6.1 (2.0 is in beta) |

The code also has about 190 `TODO` and `FIXME` notes, one benchmark, and a few
very large files. `commands.rs` alone is over 7,000 lines.

### 1.1 Baseline and triage

- [ ] **1.1.1** Release `26.12` (D2).
- [ ] **1.1.2** Measure startup, typing latency, scrolling, large files, very long lines and memory use. Record the results in `docs/performance.md`.
- [ ] **1.1.3** Review every `TODO` and `FIXME`. Fix it, open an issue for it or delete it.
- [ ] **1.1.4** Review the most common open bugs in Helix, check which affect Nelix, and open an issue for each.
- [ ] **1.1.5** Label the issues found above as M1 or later, so M1 has a fixed scope.

### 1.2 Tests and CI

- [ ] **1.2.1** Add integration tests for the areas later milestones change: scrolling, soft wrap, splits, reload and config loading.
- [ ] **1.2.2** Add benchmarks for the 1.1.2 measurements and report regressions in CI.
- [ ] **1.2.3** Fix unreliable tests and CI jobs, including the four write tests that fail when run as root.
- [ ] **1.2.4** Check dependencies for security advisories and license problems in CI.

### 1.3 Toolchain and dependencies

- [ ] **1.3.1** Move to the latest stable Rust and update the version policy in `CONTRIBUTING.md` (D3).
- [ ] **1.3.2** Move every crate to the latest stable Rust edition.
- [ ] **1.3.3** Update all compatible dependencies.
- [ ] **1.3.4** Update `gix`, `termina` and `crossterm`, one pull request each.
- [ ] **1.3.5** Remove the `unicode-width` pin, checking that emoji and wide characters still line up.
- [ ] **1.3.6** Remove unused dependencies, and replace unmaintained ones.
- [ ] **1.3.7** Update tree-sitter grammars, GitHub Actions, the Nix flake and mdBook.

### 1.4 Known bugs

These were found by reading the code while writing this roadmap. 1.1.3 and 1.1.4 will add more.

- [ ] **1.4.1** Renaming a folder leaves open files inside it pointing at their old paths.
- [ ] **1.4.2** `:reload-all` replaces unsaved changes without warning.
- [ ] **1.4.3** Moving a file to a different drive or filesystem fails.
- [ ] **1.4.4** Creating, renaming or deleting a file can freeze the editor while a language server replies.
- [ ] **1.4.5** Selecting a bracket pair from its opening character has a known failure, noted in the movement tests.
- [ ] **1.4.6** Remove avoidable crashes: replace `unwrap()` calls that bad input, files or servers could trigger.
- [ ] **1.4.7** Fix every issue labeled M1 in 1.1.5.

### 1.5 Refactoring

- [ ] **1.5.1** Put all conversion between text and screen positions behind one tested interface, and remove the deprecated functions. *Needed for M2.*
- [ ] **1.5.2** Let the layout reserve space for a sidebar beside the editor splits. *Needed for M4.*
- [ ] **1.5.3** Move file create, copy, move and delete into one non-blocking module. *Needed for M4.*
- [ ] **1.5.4** Describe every setting in one place: name, type, default, limits and help text. *Needed for M5.*
- [ ] **1.5.5** Split the largest files, starting with `commands.rs` and `typed.rs`, by topic.
- [ ] **1.5.6** Bring `docs/architecture.md` up to date.

### 1.6 Performance

- [ ] **1.6.1** Profile the slowest results from 1.1.2 and list the causes.
- [ ] **1.6.2** Make very long lines fast, such as minified JavaScript. They are currently processed as one block.
- [ ] **1.6.3** Reuse git repository lookups instead of repeating them for each file.
- [ ] **1.6.4** Fix the remaining causes from 1.6.1 until the D6 targets are met.

**Done when**

- Every M1 issue is closed, and no known bug loses data or crashes the editor.
- The D6 targets are met and CI guards them.
- Every dependency is on its latest stable release, or the reason it isn't is written down.

## M2: Code folding

**Goal:** collapse and expand functions, classes, blocks and comments, with
predictable movement and editing around them.

**Where we are now:** no folding support. Some languages ship fold queries, but
nothing reads them. Upstream request: [helix#1840](https://github.com/helix-editor/helix/issues/1840).

### 2.1 Foundation

- [ ] **2.1.1** Store folds for each view, so two splits of one file can fold differently.
- [ ] **2.1.2** Keep folds in place through edits, undo and reload.
- [ ] **2.1.3** Teach the text layout to skip folded lines, including with soft wrap and inline hints.

### 2.2 Finding folds

- [ ] **2.2.1** Read fold ranges from tree-sitter queries and update them as the text changes.
- [ ] **2.2.2** Fall back to indentation for languages without a query.
- [ ] **2.2.3** Write fold queries for the D20 languages.
- [ ] **2.2.4** Check fold queries in `cargo xtask query-check` and list support in the generated language table.

### 2.3 Using folds

- [ ] **2.3.1** Add commands and keys to toggle a fold, fold all and open all (D8).
- [ ] **2.3.2** Show closed folds with a summary such as `… 24 lines`, and add gutter markers that can be clicked.
- [ ] **2.3.3** Apply the D9 rules to movement, search, jumps, diagnostics and multiple selections.
- [ ] **2.3.4** Add theme colors for folds, with sensible fallbacks for themes that don't set them.
- [ ] **2.3.5** Document folding in the book and the tutor.

**Done when**

- Folding works in every D20 language, and by indentation in others.
- No command moves a cursor into hidden text or edits it unexpectedly.
- Scrolling a file with many folds meets the D6 targets.

## M3: Automatic file reload

**Goal:** buffers stay in step with the files on disk, and unsaved work is never lost.

**Where we are now:** files reload only through `:reload` and `:reload-all`.
Saving over a file changed elsewhere is blocked, but nothing warns about it
earlier. Language servers hear only about changes Nelix makes itself. Upstream
request: [helix#1125](https://github.com/helix-editor/helix/issues/1125).

### 3.1 Watching files

- [ ] **3.1.1** Add a file watcher service that other features can subscribe to.
- [ ] **3.1.2** Watch open files, including through symlinks and when another program replaces the file while saving.
- [ ] **3.1.3** Combine bursts of changes, such as a branch switch, and ignore Nelix's own saves.
- [ ] **3.1.4** Fall back to checking on focus and at intervals where notifications don't work.

### 3.2 Reloading

- [ ] **3.2.1** Reload unmodified buffers, keeping cursors, scroll position, folds and undo history.
- [ ] **3.2.2** Compare file contents, so a changed timestamp alone does nothing.
- [ ] **3.2.3** Mark buffers that conflict with the disk and offer the D10 choices.
- [ ] **3.2.4** Handle files that are deleted, moved or changed to read-only (D12).
- [ ] **3.2.5** Work correctly with auto-save, so it never overwrites an outside change.

### 3.3 Integration

- [ ] **3.3.1** Tell language servers about changes made outside Nelix.
- [ ] **3.3.2** Refresh git markers and the branch name after outside git commands.
- [ ] **3.3.3** Document the behavior in the book.

**Done when**

- Switching git branches with 50 open files updates every unmodified buffer without freezing.
- Tests cover every combination of edited or unedited buffer with changed, deleted or replaced file.
- It works on Linux, macOS and Windows, and on a network drive through the fallback.

## M4: File tree

**Goal:** a fast sidebar for browsing and managing files from the keyboard,
closed by default.

**Where we are now:** `Space e` opens a picker that lists one folder at a time
and can't change files. Creating, renaming and deleting already notify language
servers, but there is no copy operation. Upstream request:
[helix#200](https://github.com/helix-editor/helix/issues/200).

### 4.1 Sidebar

- [ ] **4.1.1** Add the sidebar: closed at startup, opened and closed with `Space e` (D13), resizable, and well behaved in narrow terminals.
- [ ] **4.1.2** Load folders only when expanded, so very large projects open instantly.
- [ ] **4.1.3** Show folders first, git status, open and modified files, and ignored files (D15).
- [ ] **4.1.4** Update from the M3 file watcher.

### 4.2 Focus and navigation

- [ ] **4.2.1** Move focus between tree and editor with `Space e` and the window keys, and make the focused side obvious.
- [ ] **4.2.2** Give the tree its own keys, active only while it is focused.
- [ ] **4.2.3** Reveal the current file in the tree.
- [ ] **4.2.4** Open files in place or in a horizontal or vertical split.
- [ ] **4.2.5** Filter the tree by typing.
- [ ] **4.2.6** Support the mouse for opening, expanding, scrolling and resizing.

### 4.3 File operations

Proposed keys while the tree is focused:

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `h` / `l` | Collapse / expand or open | `y` | Copy |
| `j` / `k` | Down / up | `x` | Cut |
| `a` | Create file, or folder if the name ends in `/` | `p` | Paste here |
| `r` | Rename | `d` | Move to trash |
| `v` | Mark several items | `D` | Delete permanently |
| `s` / `S` | Open in horizontal / vertical split | `Y` | Copy path to clipboard |
| `/` | Filter | `.` | Show or hide hidden and ignored files |
| `?` | Show all keys | `Esc` | Return to the editor |

- [ ] **4.3.1** Create files and folders, including missing parent folders.
- [ ] **4.3.2** Rename and move, updating open buffers and letting language servers update imports.
- [ ] **4.3.3** Copy files and folders.
- [ ] **4.3.4** Delete to the trash or permanently, with confirmation (D14).
- [ ] **4.3.5** Apply operations to several marked items.
- [ ] **4.3.6** Ask before overwriting, and before deleting or replacing a file with unsaved changes.
- [ ] **4.3.7** Report failures clearly, including which items succeeded when only some did.
- [ ] **4.3.8** Document the tree in the book and the tutor.

**Done when**

- Every operation in the table works from the keyboard on Linux, macOS and Windows.
- No operation overwrites or permanently deletes anything without confirmation.
- The tree opens within 100 ms in a project with 100,000 files.

## M5: Settings and language tools

**Goal:** nobody needs to edit a config file. Settings are changed in a menu, and
a language is set up by switching it on.

**Where we are now:** settings live in `config.toml` and `languages.toml`.
`:set-option` changes one until the editor closes, but nothing saves it. Nelix
configures 204 language servers for 186 languages, plus formatters for 38, but
people must install each program themselves. If one is missing, Nelix only notes
it in the debug log.

### 5.1 Settings menu

- [ ] **5.1.1** Build the form controls: checkbox, dropdown, number, list, color, key capture and text.
- [ ] **5.1.2** Build the menu, opened with `:settings` and a key, with categories, search and help text for each setting.
- [ ] **5.1.3** Group settings as Appearance, Editing, Files, Search, Interface, Languages, Key bindings and Advanced.
- [ ] **5.1.4** Generate the menu from the 1.5.4 descriptions, and fail CI if a setting is missing from it.
- [ ] **5.1.5** Preview changes immediately, show which settings differ from the default, and allow resetting each one.
- [ ] **5.1.6** Use free text only where nothing else fits, and check it as it is typed.

### 5.2 Saving settings

- [ ] **5.2.1** Write changes while keeping comments, order and formatting (D17).
- [ ] **5.2.2** Choose between saving for the user and for the current workspace, respecting workspace trust.
- [ ] **5.2.3** Save safely if the file changed since it was read, or is read-only as on NixOS.
- [ ] **5.2.4** If a config file is broken, start with the valid settings and offer to fix the rest.

### 5.3 Themes and key bindings

- [ ] **5.3.1** Add a theme browser with live preview, including separate light and dark themes.
- [ ] **5.3.2** Add a key binding editor: search by command or key, press the new keys, and see conflicts.

### 5.4 Tool installer

- [ ] **5.4.1** Define the tool list format: version, platforms, download address, checksum, license, required programs and how to start it (D21).
- [ ] **5.4.2** Download in the background with progress, cancel, retry and proxy support.
- [ ] **5.4.3** Verify checksums and install in one step, so an interrupted download never leaves a broken tool.
- [ ] **5.4.4** Provide private copies of Node.js and Python when a tool needs them (D19).
- [ ] **5.4.5** Update, roll back and remove tools, and show the disk space they use.
- [ ] **5.4.6** Test every listed tool on every supported platform on a schedule, so broken downloads are found early.

### 5.5 Languages

- [ ] **5.5.1** Add a Languages page listing each language as active, available, missing a requirement or unsupported here.
- [ ] **5.5.2** Activate a language in one step: install its server, formatter and linter, then start them in files already open.
- [ ] **5.5.3** Choose tools from a dropdown where there are several, and switch format on save on or off.
- [ ] **5.5.4** Offer to set up a language when one of its files is first opened, with a way to decline for good (D23).
- [ ] **5.5.5** Support the D20 launch languages, each with tested defaults for server, formatter and linter.
- [ ] **5.5.6** Explain failures in plain words with a fix, in the menu and in `nlx --health`.
- [ ] **5.5.7** Rewrite the configuration and language chapters of the book around the menu.

**Done when**

- Every setting can be changed in the menu, and CI enforces it.
- On a new machine, a D20 language goes from off to working completions,
  diagnostics and formatting with one action, given the toolchains in D19.
- An existing hand-written config keeps working, and saving from the menu changes only the edited settings.

## M6: To be decided

Folding was listed twice, so this place is open until [D1](#general) is answered.
Its steps will be written then.

## Out of scope

These aren't planned. Adding one means changing this roadmap first.

- A plugin system or scripting language
- A graphical version outside the terminal
- Installing language toolchains such as Rust, Go or Java
