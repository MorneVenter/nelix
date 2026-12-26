# Nelix roadmap

This is the plan for Nelix's next major features: what we will build, in what
order, and how we will know each part is finished.

**Status:** M1 to M9 are done and M10 is next. All [decisions](#decisions) are made.
**Last updated:** 2026-12-26

| Milestone | Outcome | Depends on | Status |
| --- | --- | --- | --- |
| [M1: Stabilize and modernize](#m1-stabilize-and-modernize) | A clean, fast, current base to build on | None | Done |
| [M2: Code folding](#m2-code-folding) | Collapse and expand code in any supported language | M1 | Done |
| [M3: Automatic file reload](#m3-automatic-file-reload) | Buffers follow changes made on disk, without losing edits | M1 | Done |
| [M4: File tree](#m4-file-tree) | A sidebar for browsing and managing files | M1, M3 | Done |
| [M5: Settings and language tools](#m5-settings-and-language-tools) | Settings changed in a menu, and common languages set up with one action | M1 | Done |
| [M6: Release pipelines](#m6-release-pipelines) | One tag builds, tests and publishes Nelix everywhere | M1 | Done |
| [M7: Documentation site](#m7-documentation-site) | A new site, written and designed for Nelix | M2 to M6 | Done |
| [M8: General cleanup](#m8-general-cleanup) | Leftovers from earlier milestones are fixed | None | Done |
| [M9: Git review and polish](#m9-git-review-and-polish) | Review and stage changes, compare versions side by side, and close small everyday gaps | M2, M3, M4 | Done |
| [M10: Package managers](#m10-package-managers) | Nelix can be installed with Homebrew and winget | M6, the beta | Not started |

`26.12` is a [beta](#beta), released on 2026-12-26, before M8. The [first proper
release](#first-release) follows in 2027, when M1 to M9 are done. M10 can come before
or after it.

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
"Yes" accepts the recommendation. If an answer changes later, update the steps it
affects.

### General

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D1 | Code folding was listed as both M2 and M6. What should M6 be? | Keep folding as M2 and make M6 **session persistence**: reopen files, splits, cursor positions and folds where you left off. The other candidates are side-by-side diffs and an integrated terminal. | No. M6 is new release pipelines and M7 is a new documentation site. |
| D2 | `26.12` is still unreleased. Does it ship before M1? | Yes. Release it now, so M1 has a published version to compare against and fall back to. | No. Originally only after every milestone. Changed on 2026-12-26: `26.12` is released as a beta after M7, and the first proper release waits until M1 to M8 are done. Changed again the same day: it also waits for M9 (D35). |

### M1 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D3 | `CONTRIBUTING.md` keeps the minimum Rust version low by following Firefox, which conflicts with using the latest tooling. Which wins? | Follow the latest stable Rust and change the policy. The cost is that distributions with an older Rust can't build Nelix from their own packages. | Yes |
| D4 | Should we move to `ropey` 2.0, the library that stores text, while it is still in beta? | No. Stay on 1.6 and revisit when 2.0 is stable. It touches almost every crate. | Yes |
| D5 | May M1 change how the editor behaves? | Only to fix bugs. Default keys, commands and config stay the same. | Yes |
| D6 | What counts as fast enough? | On an ordinary laptop: opens in under 50 ms, 99% of key presses drawn within 16 ms, and a 200 MB file stays editable. Confirm once 1.1.1 has real measurements. | Yes |

### M2 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D7 | What decides where code can fold? | Tree-sitter queries, falling back to indentation for languages without one. Leave out language server folding, so folds are the same with or without a server. | Yes |
| D8 | Which keys? | Under the existing `z` view menu, where these are free: `zf` toggle, `zF` fold all, `zO` open all. | Yes |
| D9 | What happens when a cursor, search result or jump lands inside a fold? | The fold opens. Moving up or down steps over a closed fold, and editing a selection that spans one affects the hidden text too. | Yes |

### M3 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D10 | What happens when a file changes on disk and the buffer has unsaved edits? | Never overwrite the edits. Mark the buffer as conflicted and offer: reload from disk, keep mine, or compare. | Yes |
| D11 | Should automatic reload be a setting? | No. It is always on, because it never discards edits and a reload can be undone. | Yes |
| D12 | What happens when an open file is deleted on disk? | Keep the buffer open and mark it as deleted. Saving recreates the file. | Yes |

### M4 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D13 | `Space e` already opens a picker-style file explorer. What happens to it? | `Space e` opens the tree instead. The picker stays on `Space .`, which opens it at the current file's folder. | Yes |
| D14 | Does deleting a file move it to the trash or remove it permanently? | Trash by default, with a separate key and confirmation for permanent deletion. Where there is no trash, such as over SSH, ask before deleting permanently. | Yes |
| D15 | What does the tree show? | One root, the workspace, on the left unless a setting puts it on the right or in a floating window. Hidden and git-ignored files are dimmed, with a key to hide them. | Yes |

### M5 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D16 | Does "all settings" include themes and key bindings? | Yes to both. Otherwise people still have to edit files by hand. | Yes |
| D17 | Where are settings stored? | In the current `config.toml` and `languages.toml`. The menu writes them and keeps comments and hand edits, so existing setups and dotfiles keep working. | Yes |
| D18 | Where do downloaded tools go? | Nelix's data folder, `~/.local/share/nelix/tools` on Linux, rather than a new dot folder in the home directory. It shouldn't be a cache folder, because cleanup programs would delete installed tools. | Yes |
| D19 | Many servers need another program to run, such as Node.js, Python or Java. Who provides it? | Nelix downloads its own private Node.js and Python when a tool needs them. Language toolchains such as Rust, Go, Java and .NET must already be installed, and the menu says so if one is missing. | Yes |
| D20 | Which languages are supported at launch? Nelix configures servers for 186, and each needs tested install steps on every platform. | Start with 15: Rust, Python, TypeScript, JavaScript, Go, C, C++, Java, C#, Lua, Bash, HTML, CSS, JSON and YAML. Add more in batches. The others keep working as they do today. | Yes. Other languages keep manual configuration as the fallback. |
| D21 | Where does the list of installable tools come from? | A list we maintain in this repository, with a fixed version and checksum per platform. It updates with each Nelix release. | Yes |
| D22 | Nelix has no way to run linters that aren't language servers. Do we build one? | Not at first. Support linters that act as language servers, such as Ruff, Biome and golangci-lint through its wrapper. | Yes |
| D23 | When may Nelix download something? | Only after the person activates a language or accepts an update. Opening a file may offer to set up its language, but never downloads on its own. | Yes |
| D24 | Which copy runs if a tool is also installed on the system? | A command set by the user, then the copy Nelix installed, then the system's. | Yes |

### M6 and M7 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D25 | Do we pay to sign the macOS and Windows builds? Without it, people who download Nelix in a browser see a security warning. It needs a paid Apple developer account and a Windows signing certificate. | Not for the first release. Publish checksums and signed build records, which are free, and add paid signing if the warnings put people off. | No paid signing. Publish the free checksums and build records, and explain the warning in the install guide. |
| D26 | Where do we publish? | GitHub Releases with an install script, Homebrew, winget and a Debian package. Leave other package managers to volunteers. | Yes. Changed on 2026-12-26: only GitHub Releases, with the install script and all downloads, to begin with. Homebrew and winget became a milestone of their own, now M10. |
| D27 | Do we keep mdBook for the documentation site? | Yes, with our own design. The generated pages already work with it, and it needs no extra toolchain. A different site generator gives more design freedom, but adds one to maintain. | Yes |

### M9 decisions

| ID | Question | Recommendation | Answer |
| --- | --- | --- | --- |
| D28 | How far does Nelix go in changing a git repository? | Undo, stage and unstage one change or a whole file. Commits, branches and pushing stay in people's git tool. | Yes |
| D29 | What does the git work: the `gix` library or the `git` program? | `gix` for everything that reads, such as blame, history and diffs, so that works without git installed. The `git` program for staging, so filters, line endings and locks behave as people expect. Without it, staging says what is missing. | Yes |
| D30 | Which keys? `Space g` lists the changed files, and `Space G` is the debugger. | Turn `Space g` into a git menu. The changed files move to `Space g g`. | Yes |
| D31 | How does blame appear? | On a key, in a popup for the current line. Nothing is drawn beside the text, and there is no setting. | Yes |
| D32 | What can the side-by-side diff compare a file with? | The last commit, or an older one picked from the history of the file. Also the file on disk after a conflict with another program (D10). Not branches, what is staged, or two unrelated files. | Yes |
| D33 | How are the two sides laid out? | Lined up with blank filler rows, and scrolling together. The left is read-only, the right is the real file and can be edited. Unchanged parts are folded. A terminal that is too narrow gets a diff in one column. | Yes |
| D34 | How are merge conflicts resolved? | In the file itself: conflicts are colored, and keys go to the next one and keep ours, theirs or both. No three-way view. | Yes |
| D35 | Does the first proper release wait for M9? | No. M9 can come after it. | It waits for M9, but not for M10. |
| D36 | What may the list of recent files store? | Only paths, on this computer, listed for each workspace. No setting, and no cursor positions or sessions. | Yes |
| D37 | When are all matches of a search highlighted, with a count such as `3/17`? | While typing the search and while stepping with `n` and `N`. `Escape` in normal mode or an edit clears them. No setting. | Yes |
| D38 | What does staging do with unsaved edits? | Stage the text in the buffer, because the marks in the gutter include unsaved edits too. Staging never saves the file. | Yes |
| D39 | How does the file tree show folders? | With a minimal icon of an open or closed folder, in place of the arrows `▾` and `▸`. | Yes |
| D40 | Which keys does the file tree have? | Letters for everything, close to those of file trees in Neovim, such as `o` to open. The arrow keys and `Enter` work too, but nobody needs them. | Yes |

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
| Staging runs the `git` program, and a repository's own config can make it start other programs, such as filters. | M9 | Only stage in a trusted workspace (9.1.1). Reading keeps the limits `gix` already has in untrusted ones. |
| A mistake in staging could damage what someone has staged. | M9 | Leave the index to `git`, and test partly staged files, CRLF, filters and files without a final newline. |
| Blame may be slow in files with a long history. | M9 | Measure it first (9.1.3). It runs in the background and can be stopped. If it stays too slow, reopen D29. |
| Lining up a diff changes how text maps to the screen, like folding did. | M9 | Go through `TextAnnotations`, so scrolling, clicks and gutters follow. Build it (9.2.1) before anything on top. |

## M1: Stabilize and modernize

**Goal:** a clean, stable, current and well-tested base for the milestones that follow.

**Where we started**

| Item | At the start | Latest stable, December 2026 |
| --- | --- | --- |
| Rust | 1.90 | 1.100.1 |
| Rust edition | 2021 (`nelix-lsp-types` uses 2018) | 2024 or newer |
| `gix` (git support) | 0.85 | 0.91 |
| `termina` (terminal, Linux and macOS) | 0.3 | 0.4 |
| `crossterm` (terminal, Windows) | 0.28 | 0.29 |
| `unicode-width` (character widths) | Pinned to 0.1.12 | 0.2.3 |
| `ropey` (text storage) | 1.6.1 | 1.6.1 (2.0 is in beta) |

The code also had about 190 `TODO` and `FIXME` notes, one benchmark, and a few
very large files. `commands.rs` alone was over 7,000 lines.

**What is left:** nothing. The grammar updates that 1.3.7 couldn't finish are now
step 8.1.1.

### 1.1 Baseline and triage

- [x] **1.1.1** Measure startup, typing latency, scrolling, large files, very long lines and memory use. Record the results in `docs/performance.md`.
  - Completed: 2026-12-24 in #6
  - Notes: `cargo xtask bench` takes the measurements.
- [x] **1.1.2** Review every `TODO` and `FIXME`. Fix it, open an issue for it or delete it.
  - Completed: 2026-12-24 in #20
  - Notes: Four bugs are fixed, and #8 to #19 describe the ones that need more work. The rest were ideas, or no longer applied, and were removed.
- [x] **1.1.3** Review the most common open bugs in Helix, check which affect Nelix, and open an issue for each.
  - Completed: 2026-12-24 in #7
  - Notes: Looked at 150 of Helix's 428 open bugs: the most voted, the most discussed, and those about crashes. The ones that affect Nelix were fixed directly instead of opening issues. What is left is in 1.4.12.
- [x] **1.1.4** Label the issues found above as M1 or later, so M1 has a fixed scope.
  - Completed: 2026-12-24 in #21
  - Notes: M1 is #8, #9, #10, #13, #17 and #18. Later is #11, #12, #14, #15, #16 and #19.
  - Notes: An issue is `M1` if it changes text or selections wrongly, leaves a language server out of step, or is in code that a later milestone builds on. Anything else is `later`. Label new bugs the same way, but one that loses data or crashes the editor is always `M1`.

### 1.2 Tests and CI

- [x] **1.2.1** Add integration tests for the areas later milestones change: scrolling, soft wrap, splits, reload and config loading.
  - Completed: 2026-12-24 in #6
- [x] **1.2.2** Add benchmarks for the 1.1.1 measurements and report regressions in CI.
  - Completed: 2026-12-24 in #6
  - Notes: CI compares each pull request with the commit it is based on.
- [x] **1.2.3** Fix unreliable tests and CI jobs, including the four write tests that fail when run as root.
  - Completed: 2026-12-24 in #6
  - Notes: The four write tests were the only unreliable ones found.
- [x] **1.2.4** Check dependencies for security advisories and license problems in CI.
  - Completed: 2026-12-24 in #6
  - Notes: `cargo deny check`, set up in `deny.toml`.
- [x] **1.2.5** Make test failures easier to see and to understand.
  - Completed: 2026-12-24 in #7
  - Notes: CI runs the integration tests even if a unit test failed. Test steps without keys work, and the helpers quit whatever is open.
- [x] **1.2.6** Run clippy on the Windows code in CI.
  - Completed: 2026-12-24 in #7
  - Notes: The lint job runs clippy again for `x86_64-pc-windows-gnu`. Both runs now include the integration tests.

### 1.3 Toolchain and dependencies

- [x] **1.3.1** Move to the latest stable Rust and keep `rust-toolchain.toml` and `Cargo.toml` in step (D3).
  - Completed: 2026-12-24 in #6
  - Notes: 1.100.1.
- [x] **1.3.2** Move every crate to the latest stable Rust edition.
  - Completed: 2026-12-24 in #6
  - Notes: 2024.
- [x] **1.3.3** Update all compatible dependencies.
  - Completed: 2026-12-24 in #6
  - Notes: Two aren't on their latest stable release. `smallvec` 2.0 came out on 2026-12-25, and `ropey`, `gix` and `parking_lot` still need 1.x. `tree-house` is on a commit after its last release, see 1.6.6.
- [x] **1.3.4** Update `gix`, `termina` and `crossterm`, one pull request each.
  - Completed: 2026-12-24 in #6
  - Notes: Updated together, not in one pull request each, because the dependencies were updated as a whole.
- [x] **1.3.5** Remove the `unicode-width` pin, checking that emoji and wide characters still line up.
  - Completed: 2026-12-24 in #6
- [x] **1.3.6** Remove unused dependencies, and replace unmaintained ones.
  - Completed: 2026-12-24 in #6
  - Notes: `jiff` replaces `chrono`.
- [x] **1.3.7** Update tree-sitter grammars, GitHub Actions, the Nix flake and mdBook.
  - Completed: 2026-12-25 in #26
  - Notes: GitHub Actions, the Nix flake and mdBook were updated in #6, and 154 grammars in #7. Every D20 language is up to date.
  - Notes: The remaining grammars moved to 8.1.1, because nothing before the release depends on them.

### 1.4 Known bugs

These were found by reading the code while writing this roadmap. 1.1.2 and 1.1.3 will add more.

- [x] **1.4.1** Renaming a folder leaves open files inside it pointing at their old paths.
  - Completed: 2026-12-24 in #6
- [x] **1.4.2** `:reload-all` replaces unsaved changes without warning.
  - Completed: 2026-12-24 in #6
  - Notes: It skips buffers with unsaved changes and lists them.
- [x] **1.4.3** Moving a file to a different drive or filesystem fails.
  - Completed: 2026-12-24 in #6
- [x] **1.4.4** Creating, renaming or deleting a file can freeze the editor while a language server replies.
  - Completed: 2026-12-24 in #6
- [x] **1.4.5** Selecting a bracket pair from its opening character has a known failure, noted in the movement tests.
  - Completed: 2026-12-24 in #6
- [x] **1.4.6** Remove avoidable crashes: replace `unwrap()` calls that bad input, files or servers could trigger.
  - Completed: 2026-12-24 in #6
  - Notes: Covers what servers, debug adapters, the environment and the working directory can trigger. New finds are ordinary bugs.
- [x] **1.4.7** Fix every issue labeled M1 in 1.1.4.
  - Completed: 2026-12-24 in #22
  - Notes: #8, #9, #10, #13, #17 and #18. About 30 bugs found in 1.1.3 and by fuzzing were fixed in #7, with tests for most.
  - Notes: The smaller finds without an issue moved to 1.4.12.
- [x] **1.4.8** Large files lose highlighting for good when one parse is slow.
  - Completed: 2026-12-24 in #7
  - Notes: A full parse may take 3 seconds and an update 2. A failed update is followed by a full parse, and a text that is too slow is tried again at most once a minute. `Document::syntax` waits up to a second after an edit.
- [x] **1.4.9** Waiting for a language server still freezes the editor in some commands.
  - Completed: 2026-12-24 in #7
  - Notes: Completions are inserted at once, and edits such as imports follow when the server replies. The remaining waits were fixed in 1.4.11.
- [x] **1.4.10** Shell commands and the debugger freeze the editor while they run.
  - Completed: 2026-12-24 in #7
  - Notes: `Foreground` in `nelix-term/src/job/foreground.rs` holds back input while a program runs, and Esc or Ctrl-c stops it. The debugger was tested with a fake adapter only. The remaining waits were fixed in 1.4.11.
- [x] **1.4.11** The editor still waits in a few places.
  - Completed: 2026-12-25 in #23
  - Notes: Quitting, closing and reloading wait with `Context::after_writes`, which Esc stops. Yanking runs in the background, and pasting and replacing can be stopped too. `%sh{}` in formatter arguments counts toward the 5 seconds for formatting.
  - Notes: Other uses of a clipboard register, such as in prompts, searches, macros and `%reg{+}`, still block, but for 2 seconds at most.
- [x] **1.4.12** Settle the smaller finds of 1.4.7.
  - Completed: 2026-12-25 in #24
  - Notes: Fixed: `:open` completion after a folder with spaces, completions that repeat a prefix such as `$` or `foo-`, the order of global search results, and location previews in files with a lone `\r`.
  - Notes: `xy10p` on a last line without a line ending still pastes on that line, because `x` selects no line ending there and a paste inserts what was yanked. Pasting whole lines after such a line joined them to it, which is fixed.
  - Notes: Saving through a chain of symbolic links and reading V3 pack files already work, and now have tests. So do diagnostics after `:lsp-restart`, reordering adjacent selections, and finding the runtime next to an executable whose path can't be resolved.
  - Notes: Global search now lists files on one thread to keep their order, and still searches them on several. 9,800 files took 0.15 seconds instead of 0.04.

### 1.5 Refactoring

- [x] **1.5.1** Put all conversion between text and screen positions behind one tested interface, and remove the deprecated functions. *Needed for M2.*
  - Completed: 2026-12-24 in #6
  - Notes: The interface is `position.rs` in `nelix-core`, with `View` on top.
- [x] **1.5.2** Let the layout reserve space for a sidebar beside the editor splits. *Needed for M4.*
  - Completed: 2026-12-24 in #7
  - Notes: `Editor::set_sidebar_width` reserves columns left of the splits, and `Tree::sidebar_area` says where to draw. The splits keep 40 columns, and a sidebar under 10 is hidden. 4.1.1 has to draw it, including its border, and handle its mouse events.
- [x] **1.5.3** Move file create, copy, move and delete into one non-blocking module. *Needed for M4.*
  - Completed: 2026-12-24 in #6
  - Notes: `FileOperation` in `nelix-view`.
- [x] **1.5.4** Describe every setting in one place: name, type, default, limits and help text. *Needed for M5.*
  - Completed: 2026-12-24 in #7
  - Notes: `SETTINGS` in `nelix-view/src/editor/settings.rs` describes each `[editor]` setting, and tests check it against `Config`. The book's tables are generated from it. For M5, categories (5.1.3) still have to be added, and `theme`, `keys` (D16) and the language settings are not covered.
- [x] **1.5.5** Split the largest files, starting with `commands.rs` and `typed.rs`, by topic.
  - Completed: 2026-12-25 in #25
  - Notes: `commands.rs` went from 7,000 to 800 lines and `typed.rs` to 400, in #6 and #25. `document.rs` went from 2,900 to 1,000 and `ui/editor.rs` from 2,000 to 750 in #25, and `editor.rs` in `nelix-view` from 2,500 to 1,400 in #7.
  - Notes: The other long files keep to one topic. `movement.rs` is mostly tests, `nelix-lsp-types` and `client.rs` follow the protocol, and `commands/lsp.rs` has the language server commands.
- [x] **1.5.6** Bring `docs/architecture.md` up to date.
  - Completed: 2026-12-24 in #6

### 1.6 Performance

- [x] **1.6.1** Profile the slowest results from 1.1.1 and list the causes.
  - Completed: 2026-12-24 in #6
  - Notes: In `docs/performance.md`.
- [x] **1.6.2** Make very long lines fast, such as minified JavaScript. They are currently processed as one block.
  - Completed: 2026-12-24 in #6
  - Notes: Typing in a 1 MB line can still take over 16 ms.
- [x] **1.6.3** Reuse git repository lookups instead of repeating them for each file.
  - Completed: 2026-12-24 in #6
- [x] **1.6.4** Fix the remaining causes from 1.6.1 until the D6 targets are met.
  - Completed: 2026-12-24 in #6
  - Notes: By parsing in the background. `docs/performance.md` lists the remaining limits.
- [x] **1.6.5** Don't make common keys wait for the exact syntax tree.
  - Completed: 2026-12-25 in #26
  - Notes: Enter still uses the exact tree, so the indentation is always right, but the tree is now ready in time. Right after a letter in a 10,000 line file it takes 8 ms instead of 76, because of 1.6.6.
  - Notes: Some mistakes outside any function, such as `fnx` for `fn`, make tree-sitter take 0.2 to 0.9 seconds in such a file. Enter then still waits, for a second at most.
- [x] **1.6.6** Reduce what background parsing costs.
  - Completed: 2026-12-25 in #26
  - Notes: `tree-house` is now on a commit that searches only what an edit changed for embedded languages. An update takes 3 ms instead of 21 in a 10,000 line file, and 0.2 seconds instead of 0.55 in a 1 MB line. Go back to a release once one has this.
  - Notes: Drawing a key press in a 1 MB line was slow because the main thread freed the old syntax tree, which takes 25 to 40 ms there. The parser's thread does it now. Typing takes 12 to 13 ms, but on GitHub's runner still 27 ms at the end of the line.
  - Notes: Colors appear late because of loading the language: compiling the Rust queries takes about 90 ms and parsing 10,000 lines 50 ms. Compiling two queries at once saved 11 ms for Rust, was slower for C# and C++, and used 3 MB more, so it was left out.
  - Notes: Memory didn't improve: 43 to 52 MB for that file, and it varies between runs. Most of the extra is freed memory that the C library keeps for each thread. Limiting that saved 6 to 10 MB, but made typing in a 1 MB line take 15 to 36 ms, so it was left as it is.

**Done when**

- Every M1 issue is closed, and no known bug loses data or crashes the editor.
- The D6 targets are met and CI guards them.
- Every dependency is on its latest stable release, or the reason it isn't is written down.

## M2: Code folding

**Goal:** collapse and expand functions, classes, blocks and comments, with
predictable movement and editing around them.

**Where we started:** no folding support. Some languages shipped fold queries, but
nothing read them. Upstream request: [helix#1840](https://github.com/helix-editor/helix/issues/1840).

**What is left:** nothing.

### 2.1 Foundation

- [x] **2.1.1** Store folds for each view, so two splits of one file can fold differently.
  - Completed: 2026-12-25 in #27
- [x] **2.1.2** Keep folds in place through edits, undo and reload.
  - Completed: 2026-12-25 in #27
  - Notes: Setting a selection opens the folds that hide one of its ends, so commands don't have to.
- [x] **2.1.3** Teach the text layout to skip folded lines, including with soft wrap and inline hints.
  - Completed: 2026-12-25 in #27
  - Notes: Code that counts lines without laying out text has to use `ClosedFolds::step_lines`. See `docs/architecture.md`.

### 2.2 Finding folds

- [x] **2.2.1** Read fold ranges from tree-sitter queries and update them as the text changes.
  - Completed: 2026-12-25 in #27
  - Notes: The query runs for the visible lines of each frame. `book/src/guides/folds.md` says which patterns are too slow for that.
- [x] **2.2.2** Fall back to indentation for languages without a query.
  - Completed: 2026-12-25 in #27
- [x] **2.2.3** Write fold queries for the D20 languages.
  - Completed: 2026-12-25 in #27
  - Notes: `nelix-core/tests/folds.rs` shows what folds in each language.
- [x] **2.2.4** Check fold queries in `cargo xtask query-check` and list support in the generated language table.
  - Completed: 2026-12-25 in #27
  - Notes: The queries of Blade, Just and LaTeX weren't valid and are fixed.

### 2.3 Using folds

- [x] **2.3.1** Add commands and keys to toggle a fold, fold all and open all (D8).
  - Completed: 2026-12-25 in #27
- [x] **2.3.2** Show closed folds with a summary such as `… 24 lines`, and add gutter markers that can be clicked.
  - Completed: 2026-12-25 in #27
  - Notes: The markers use the blank column after the line numbers, as a new gutter type `folds`.
- [x] **2.3.3** Apply the D9 rules to movement, search, jumps, diagnostics and multiple selections.
  - Completed: 2026-12-25 in #27
  - Notes: `x` on a closed fold selects its first line only. Selecting past the fold includes the hidden lines.
- [x] **2.3.4** Add theme colors for folds, with sensible fallbacks for themes that don't set them.
  - Completed: 2026-12-25 in #27
- [x] **2.3.5** Document folding in the book and the tutor.
  - Completed: 2026-12-25 in #27

**Done when**

- Folding works in every D20 language, and by indentation in others.
- No command moves a cursor into hidden text or edits it unexpectedly.
- Scrolling a file with many folds meets the D6 targets.

## M3: Automatic file reload

**Goal:** buffers stay in step with the files on disk, and unsaved work is never lost.

**Where we started:** files reloaded only through `:reload` and `:reload-all`.
Saving over a file changed elsewhere was blocked, but nothing warned about it
earlier. Language servers heard only about changes Nelix made itself. Upstream
request: [helix#1125](https://github.com/helix-editor/helix/issues/1125).

**What is left:** nothing.

### 3.1 Watching files

- [x] **3.1.1** Add a file watcher service that other features can subscribe to.
  - Completed: 2026-12-25 in #28
  - Notes: `FileWatcher` in `nelix-view`. The file tree can subscribe to it too.
- [x] **3.1.2** Watch open files, including through symlinks and when another program replaces the file while saving.
  - Completed: 2026-12-25 in #28
- [x] **3.1.3** Combine bursts of changes, such as a branch switch, and ignore Nelix's own saves.
  - Completed: 2026-12-25 in #28
  - Notes: Changes are collected until there were none for 100 ms, for a second at most.
- [x] **3.1.4** Fall back to checking on focus and at intervals where notifications don't work.
  - Completed: 2026-12-25 in #28
  - Notes: Every 5 seconds. Not tried on a real network drive.

### 3.2 Reloading

- [x] **3.2.1** Reload unmodified buffers, keeping cursors, scroll position, folds and undo history.
  - Completed: 2026-12-25 in #28
  - Notes: A reload is one step in the undo history.
- [x] **3.2.2** Compare file contents, so a changed timestamp alone does nothing.
  - Completed: 2026-12-25 in #28
- [x] **3.2.3** Mark buffers that conflict with the disk and offer the D10 choices.
  - Completed: 2026-12-25 in #28
  - Notes: The choices open when `:w` is refused, so nothing pops up while typing. `:w!` and `:reload` skip them.
- [x] **3.2.4** Handle files that are deleted, moved or changed to read-only (D12).
  - Completed: 2026-12-25 in #28
  - Notes: A file that was moved counts as deleted at its old place.
- [x] **3.2.5** Work correctly with auto-save, so it never overwrites an outside change.
  - Completed: 2026-12-25 in #28

### 3.3 Integration

- [x] **3.3.1** Tell language servers about changes made outside Nelix.
  - Completed: 2026-12-25 in #28
  - Notes: Relative patterns, which Nelix claimed to support but ignored, work too.
- [x] **3.3.2** Refresh git markers and the branch name after outside git commands.
  - Completed: 2026-12-25 in #28
- [x] **3.3.3** Document the behavior in the book.
  - Completed: 2026-12-25 in #28
  - Notes: `book/src/outside-changes.md`.

**Done when**

- Switching git branches with 50 open files updates every unmodified buffer without freezing.
- Tests cover every combination of edited or unedited buffer with changed, deleted or replaced file.
- It works on Linux, macOS and Windows, and on a network drive through the fallback.

## M4: File tree

**Goal:** a fast sidebar for browsing and managing files from the keyboard,
closed by default.

**Where we started:** `Space e` opened a picker that lists one folder at a time
and can't change files. Creating, renaming, copying and deleting already notified
language servers. Upstream request:
[helix#200](https://github.com/helix-editor/helix/issues/200).

**What is left:** nothing.

### 4.1 Sidebar

- [x] **4.1.1** Add the sidebar: closed at startup, opened and closed with `Space e` (D13), resizable, and well behaved in narrow terminals.
  - Completed: 2026-12-25 in #29
  - Notes: `FileTreePanel` in `nelix-term/src/ui`. Drag its border or press `<` and `>` to resize it. In a terminal under 50 columns it covers the splits while it has the focus. The picker stays on `Space .`.
- [x] **4.1.2** Load folders only when expanded, so very large projects open instantly.
  - Completed: 2026-12-25 in #29
  - Notes: In a project with 100,000 files the tree is complete in about 15 ms. With all of them in one folder it is drawn at once and the names follow when they are read.
- [x] **4.1.3** Show folders first, git status, open and modified files, and ignored files (D15).
  - Completed: 2026-12-25 in #29
  - Notes: The git marks come from the same source as the changed file picker, so changes that are only staged have none.
- [x] **4.1.4** Update from the M3 file watcher.
  - Completed: 2026-12-25 in #29
  - Notes: It also reads the open folders every 5 seconds, for file systems without notifications.

- [x] **4.1.5** Let people choose where the tree is: on the left, on the right or floating (D15).
  - Completed: 2026-12-26 in #36
  - Notes: `file-tree-position`. The floating tree closes when a file is opened.
- [x] **4.1.6** Show icons for files and folders where the terminal has the symbols for them.
  - Completed: 2026-12-26 in #36
  - Notes: On by default only in Kitty, Ghostty and WezTerm, because other terminals show boxes without a Nerd Font. `nerd-fonts` changes that.
- [x] **4.1.7** Type commands, searches and names in a floating window, with a setting for the last line.
  - Completed: 2026-12-26 in #36
  - Notes: `command-line`. Searches are near the bottom to leave the match visible.

### 4.2 Focus and navigation

- [x] **4.2.1** Move focus between tree and editor with `Space e` and the window keys, and make the focused side obvious.
  - Completed: 2026-12-25 in #29
- [x] **4.2.2** Give the tree its own keys, active only while it is focused.
  - Completed: 2026-12-25 in #29
  - Notes: The keys are fixed. `Space` and `:` still work as in the editor.
- [x] **4.2.3** Reveal the current file in the tree.
  - Completed: 2026-12-25 in #29
  - Notes: The tree follows the file that you edit.
- [x] **4.2.4** Open files in place or in a horizontal or vertical split.
  - Completed: 2026-12-25 in #29
- [x] **4.2.5** Filter the tree by typing.
  - Completed: 2026-12-25 in #29
  - Notes: It also finds files in folders that are closed.
- [x] **4.2.6** Support the mouse for opening, expanding, scrolling and resizing.
  - Completed: 2026-12-25 in #29

### 4.3 File operations

Keys while the tree is focused:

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

- [x] **4.3.1** Create files and folders, including missing parent folders.
  - Completed: 2026-12-25 in #29
- [x] **4.3.2** Rename and move, updating open buffers and letting language servers update imports.
  - Completed: 2026-12-25 in #29
  - Notes: `r` can move too, because the name may contain folders.
- [x] **4.3.3** Copy files and folders.
  - Completed: 2026-12-25 in #29
  - Notes: A copy beside the original gets a new name.
- [x] **4.3.4** Delete to the trash or permanently, with confirmation (D14).
  - Completed: 2026-12-25 in #29
  - Notes: The trash uses the `trash` crate. Over SSH there is none, so `d` asks whether to delete permanently.
- [x] **4.3.5** Apply operations to several marked items.
  - Completed: 2026-12-25 in #29
  - Notes: Renaming is always for one item.
- [x] **4.3.6** Ask before overwriting, and before deleting or replacing a file with unsaved changes.
  - Completed: 2026-12-25 in #29
- [x] **4.3.7** Report failures clearly, including which items succeeded when only some did.
  - Completed: 2026-12-25 in #29
- [x] **4.3.8** Document the tree in the book and the tutor.
  - Completed: 2026-12-25 in #29
  - Notes: `book/src/file-tree.md` and chapter 15 of the tutor.

**Done when**

- Every operation in the table works from the keyboard on Linux, macOS and Windows.
- No operation overwrites or permanently deletes anything without confirmation.
- The tree opens within 100 ms in a project with 100,000 files.

## M5: Settings and language tools

**Goal:** settings are changed in a menu, and a supported language is set up by
switching it on. Config files are needed only for languages outside the D20 list.

**Where we started:** settings lived in `config.toml` and `languages.toml`.
`:set-option` changed one until the editor closed, but nothing saved it. Nelix
configured 204 language servers for 186 languages, plus formatters for 38, but
people had to install each program themselves. If one was missing, Nelix only
noted it in the debug log.

**What is left:** nothing.

### 5.1 Settings menu

- [x] **5.1.1** Build the form controls: checkbox, dropdown, number, list, color, key capture and text.
  - Completed: 2026-12-25 in #30
  - Notes: There is no color control, because no setting takes a color. Themes are chosen by name.
- [x] **5.1.2** Build the menu, opened with `:settings` and a key, with categories, search and help text for each setting.
  - Completed: 2026-12-25 in #30
  - Notes: `Space ,` opens it.
- [x] **5.1.3** Group settings as Appearance, Editing, Files, Search, Interface, Languages, Key bindings and Advanced.
  - Completed: 2026-12-25 in #30
- [x] **5.1.4** Generate the menu from the 1.5.4 descriptions, and fail CI if a setting is missing from it.
  - Completed: 2026-12-25 in #30
  - Notes: A unit test opens the control for every setting in `SETTINGS` and reads the default back from it. Another test already failed if a setting had no description.
- [x] **5.1.5** Preview changes immediately, show which settings differ from the default, and allow resetting each one.
  - Completed: 2026-12-25 in #30
  - Notes: The control moves to the side while a value is chosen, so the result is visible in the editor.
- [x] **5.1.6** Use free text only where nothing else fits, and check it as it is typed.
  - Completed: 2026-12-25 in #30
  - Notes: Tables, such as custom pairs for `auto-pairs`, are typed as TOML.

### 5.2 Saving settings

- [x] **5.2.1** Write changes while keeping comments, order and formatting (D17).
  - Completed: 2026-12-25 in #30
  - Notes: `ConfigFile` in `nelix-loader`, built on `toml_edit`.
- [x] **5.2.2** Choose between saving for the user and for the current workspace, respecting workspace trust.
  - Completed: 2026-12-25 in #30
  - Notes: Settings about workspace trust are always saved for the user.
- [x] **5.2.3** Save safely if the file changed since it was read, or is read-only as on NixOS.
  - Completed: 2026-12-25 in #30
  - Notes: A change is made again on the new contents if another program saved the file. A read-only file gives an explanation.
- [x] **5.2.4** If a config file is broken, start with the valid settings and offer to fix the rest.
  - Completed: 2026-12-25 in #30
  - Notes: Each value is checked by itself, so one mistake costs only that value.

### 5.3 Themes and key bindings

- [x] **5.3.1** Add a theme browser with live preview, including separate light and dark themes.
  - Completed: 2026-12-25 in #30
- [x] **5.3.2** Add a key binding editor: search by command or key, press the new keys, and see conflicts.
  - Completed: 2026-12-25 in #30
  - Notes: Default keys that are switched off, and commands without keys, are listed too.

### 5.4 Tool installer

- [x] **5.4.1** Define the tool list format: version, platforms, download address, checksum, license, required programs and how to start it (D21).
  - Completed: 2026-12-25 in #30
  - Notes: `nelix-tools/tools.toml`. `cargo xtask tools-update` fills in the checksums.
- [x] **5.4.2** Download in the background with progress, cancel, retry and proxy support.
  - Completed: 2026-12-25 in #30
  - Notes: A download that fails is tried again by itself. After that, `Enter` tries again.
- [x] **5.4.3** Verify checksums and install in one step, so an interrupted download never leaves a broken tool.
  - Completed: 2026-12-25 in #30
  - Notes: Packages of npm and Go are pinned by lock files with checksums, and install scripts of npm packages don't run.
- [x] **5.4.4** Provide private copies of Node.js and Python when a tool needs them (D19).
  - Completed: 2026-12-25 in #30
  - Notes: Only the scripts of the tools use them, so they never appear on `PATH`.
- [x] **5.4.5** Update, roll back and remove tools, and show the disk space they use.
  - Completed: 2026-12-25 in #30
- [x] **5.4.6** Test every listed tool on every supported platform on a schedule, so broken downloads are found early.
  - Completed: 2026-12-25 in #30
  - Notes: `tools-check.yml` runs every week, and on pull requests that change the list.

### 5.5 Languages

- [x] **5.5.1** Add a Languages page listing each language as active, available, missing a requirement or unsupported here.
  - Completed: 2026-12-25 in #30
  - Notes: What is unsupported or missing is explained in the text at the bottom.
- [x] **5.5.2** Activate a language in one step: install its server, formatter and linter, then start them in files already open.
  - Completed: 2026-12-25 in #30
- [x] **5.5.3** Choose tools from a dropdown where there are several, and switch format on save on or off.
  - Completed: 2026-12-25 in #30
- [x] **5.5.4** Offer to set up a language when one of its files is first opened, with a way to decline for good (D23).
  - Completed: 2026-12-25 in #30
  - Notes: Declining is kept in the tools folder. `lsp.offer-setup` turns it off for all languages.
- [x] **5.5.5** Support the D20 launch languages, each with tested defaults for server, formatter and linter.
  - Completed: 2026-12-25 in #30
  - Notes: jdtls 1.61 and csharp-ls 0.28 aren't the latest versions. Newer ones need Java 25 and .NET 11, which few people have yet.
- [x] **5.5.6** Keep manual configuration working for every other language, and link to instructions from its entry in the menu (D20).
  - Completed: 2026-12-25 in #30
- [x] **5.5.7** Explain failures in plain words with a fix, in the menu and in `nlx --health`.
  - Completed: 2026-12-25 in #30
- [x] **5.5.8** Rewrite the configuration and language chapters of the book around the menu.
  - Completed: 2026-12-25 in #30

**Done when**

- Every setting can be changed in the menu, and CI enforces it.
- On a new machine, a D20 language goes from off to working completions,
  diagnostics and formatting with one action, given the toolchains in D19.
- An existing hand-written config keeps working, and saving from the menu changes only the edited settings.

## M6: Release pipelines

**Goal:** pushing one version tag builds, tests and publishes Nelix for every
supported platform, with no manual steps.

**Where we are now:** done. `release.yml` builds, tests and publishes from one tag,
and [docs/releases.md](docs/releases.md) explains it. The beta was the first release
made with it.

### 6.1 Building

- [x] **6.1.1** Replace `app-deploy.yml` with a new pipeline that shares its setup with the main CI.
  - Completed: 2026-12-25 in #32
  - Notes: It also runs every check of the main CI before a release.
- [x] **6.1.2** Build every platform from the same commit, locked dependencies and pinned toolchain.
  - Completed: 2026-12-25 in #32
- [x] **6.1.3** Build grammars once per platform and reuse them, to cut build time.
  - Completed: 2026-12-25 in #32
  - Notes: The built grammars are cached for each platform until they change.
- [x] **6.1.4** Provide the AppImage and Debian package for Arm Linux too.
  - Completed: 2026-12-25 in #32
- [x] **6.1.5** Install and start every package on a clean machine before publishing it.
  - Completed: 2026-12-25 in #32
  - Notes: On Linux in empty containers, on macOS and Windows on new CI machines. Each package edits and saves a file.
  - Notes: The Windows builds now include the C runtime, which a new Windows doesn't have.

### 6.2 Publishing

- [x] **6.2.1** Check that the tag, `Cargo.toml`, changelog and AppStream entry agree before building.
  - Completed: 2026-12-25 in #32
  - Notes: `cargo xtask release-check`. The tests check it too, so a pull request can't break it.
- [x] **6.2.2** Publish to GitHub Releases, with notes taken from the changelog.
  - Completed: 2026-12-25 in #32
- [x] **6.2.3** Publish checksums and signed build records for every file (D25).
  - Completed: 2026-12-25 in #32
  - Notes: Only a real release makes the build records, because they are public.
- [x] **6.2.4** Publish to the other D26 channels from the same run.
  - Completed: 2026-12-25 in #32
  - Notes: Homebrew uses our own tap. Its main list doesn't accept new projects that few people use yet.
  - Notes: Never tried for real yet: the push to the tap and the winget pull request. A dry run installs from both, but can't publish.
  - Notes: Taken out of the release on 2026-12-26 and moved to what is now M10. Dry runs still install from both.
- [x] **6.2.5** Require one approval before anything becomes public.
  - Completed: 2026-12-25 in #32
  - Notes: The reviewer is a repository setting. A release stops if it is missing.
- [x] **6.2.6** Publish all files or none, and make a failed release safe to run again.
  - Completed: 2026-12-25 in #32
  - Notes: GitHub shows the files together, once all arrived. Homebrew and winget follow, because they download from there. If one fails, running it again finishes the rest.

### 6.3 Practice

- [x] **6.3.1** Add a dry run that does everything except publish, and run it weekly.
  - Completed: 2026-12-25 in #32
  - Notes: It also runs for pull requests that change the packaging. Its packages can serve as the release candidate for R.2.
- [x] **6.3.2** Rewrite `docs/releases.md`, including how to withdraw a bad release.
  - Completed: 2026-12-25 in #32

**Done when**

- A dry run passes for every platform and channel, started by a single action.
- Someone who has never released Nelix can do it from `docs/releases.md` alone.

## M7: Documentation site

**Goal:** a documentation site written and designed for Nelix, where a new user
can find what they need and everything on it is correct.

**Where we are now:** done. The site has its own design and structure, every page is
written for Nelix, and CI checks its links, spelling, commands and config examples.
Writing it follows [our style guide](docs/writing.md).

### 7.1 Plan

- [x] **7.1.1** Review every page against the editor and mark it keep, rewrite, merge or delete.
  - Completed: 2026-12-25 in #33
  - Notes: Only the pages about folding, the file tree and changes by other programs were kept, with small edits, because they were written for Nelix. The title page, usage, pickers, surround, text objects, syntax motions, jumplist, remapping, language support and package managers became part of other pages. All others were rewritten.
- [x] **7.1.2** Define the new structure around what readers want to do: install, learn, configure, look up, contribute.
  - Completed: 2026-12-25 in #33
  - Notes: The parts are Start here, Use Nelix, Make it yours, Look it up and Contribute.
- [x] **7.1.3** Write a short style guide covering voice, terms, key notation and examples.
  - Completed: 2026-12-25 in #33
  - Notes: `docs/writing.md`.

### 7.2 Design

- [x] **7.2.1** Design a home page that shows what Nelix is, with screenshots or recordings and install steps.
  - Completed: 2026-12-25 in #33
  - Notes: Screenshots rather than recordings, because they load faster and can be read at one's own speed. They show the real editor.
- [x] **7.2.2** Replace the inherited theme with our own light and dark styles (D27).
  - Completed: 2026-12-25 in #33
  - Notes: Two color schemes instead of mdBook's five. The site follows the system unless the reader chooses one.
- [x] **7.2.3** Make it work well on phones, with a keyboard and with screen readers.
  - Completed: 2026-12-25 in #33
  - Notes: Every page was checked with axe in both color schemes, on a phone and on a desktop size. mdBook's button for the table of contents couldn't be reached with a keyboard, so ours replaces it.

### 7.3 Content

- [x] **7.3.1** Rewrite installation, including how to get past the unsigned app warnings (D25), and a first-hour guide for people new to modal editing.
  - Completed: 2026-12-25 in #33
  - Notes: The commands to install a release can only be tried by readers once there is one. Until then the page says so and leads to building from source.
- [x] **7.3.2** Rewrite the usage chapters, including folding, reload, the file tree and settings.
  - Completed: 2026-12-25 in #33
  - Notes: There are also new pages about splits and the debugger.
- [x] **7.3.3** Rewrite the Vim migration guide and add one for Helix users.
  - Completed: 2026-12-25 in #33
- [x] **7.3.4** Rewrite the reference pages, generating keys, commands, settings and languages from the code.
  - Completed: 2026-12-25 in #33
  - Notes: The default keys and the options of `nlx` are generated now too. The descriptions of commands and settings were rewritten, because the reference is made from them.
- [x] **7.3.5** Rewrite the contributor guides and the `:tutor` text to match.
  - Completed: 2026-12-25 in #33
  - Notes: The exercises of the tutorial were tried in the editor.

### 7.4 Publishing

- [x] **7.4.1** Check links, spelling and code examples in CI.
  - Completed: 2026-12-25 in #33
  - Notes: `cargo xtask docs-check` reads config examples with the code of the editor, compiles query examples and looks up `:` commands. Links to other sites are checked every week and not in pull requests, because those sites can be down.
- [x] **7.4.2** Show the docs for the latest release by default, with the development version one click away.
  - Completed: 2026-12-25 in #33
  - Notes: Until the first release, both addresses have the development version and a line on each page says that there is no release yet.
- [x] **7.4.3** Redirect old page addresses that moved.
  - Completed: 2026-12-25 in #33
  - Notes: The old addresses are in `book/book.toml`.

**Done when**

- Every page has been rewritten or deliberately kept, and no `TODO` is left.
- Helix is mentioned only for credit, licensing, the `helix` theme and the migration guide.
- Someone new to Nelix can install it and make a first edit using only the site.

## M8: General cleanup

**Goal:** the loose ends of earlier milestones are tied up before the first
proper release.

### 8.1 Grammars

- [x] **8.1.1** Update the tree-sitter grammars that 1.3.7 left out.
  - Completed: 2026-12-26 in #39
  - Notes: 20 grammars were updated. The comments in `languages.toml` say why LaTeX, embedded-template and Scheme stay on an old revision, and that EsDL, Gas and Odin use a branch that is ahead of the main one.
  - Notes: Every scanner was run on damaged and deeply nested text with an address sanitizer. 18 could crash the editor. `nlx --grammar fetch` now applies the patches in `nelix-loader/grammar-patches` to them. VHDL is not one of them: the mistake that was noted for it could not be found.
  - Notes: The mistakes are not reported upstream yet.
  - Notes: Some TSX files with syntax errors had no colors until the error was fixed, because tree-sitter never finished recovering from it. `vendor` has a copy of tree-sitter with the fix from 0.27.1, until `tree-house` uses that version.
  - Notes: The Nix workflow builds the package.
  - Notes: Moved here from 7.5.1, because it has nothing to do with the documentation site.

**Done when**

- Every grammar is current, or its entry says why it isn't.
- A file in any bundled language opens without a crash or a hang.

## M9: Git review and polish

**Goal:** people can see, understand, undo and stage their changes without leaving
Nelix, and the small things they miss most from other editors are there.

**Where we are now:** Nelix only reads git. The gutter marks lines that changed since
the last commit, `]g` and `[g` go between them, `:reset-diff-change` undoes one,
`Space g` lists changed files and the status line has the branch. There is no blame,
staging, file history or side-by-side view.

**Where this came from:** a comparison on 2026-12-26 with Helix forks, popular Neovim
plugins and the most wanted Helix features. Upstream requests:
[git support](https://github.com/helix-editor/helix/issues/227),
[blame](https://github.com/helix-editor/helix/issues/3035),
[side-by-side diffs](https://github.com/helix-editor/helix/issues/405) and
[conflicts](https://github.com/helix-editor/helix/issues/5132).
The fork [gj1118/helix](https://github.com/gj1118/helix) has versions of most of this
that are worth reading first, but with many more settings than Nelix wants.

**Not in this milestone:** commits, branches, stashes and pushing (D28), a three-way
merge view (D34), and restoring sessions (D36). The comparison also suggested replacing
in all files of a project and AI completion, which aren't planned yet.

### Starting points

- `nelix-vcs` reads git with `gix`. `DiffHandle` holds the changes between the last
  commit and the buffer, including unsaved edits. The `gix` feature `blame` is not
  switched on yet.
- `status` in `nelix-vcs/src/git.rs` compares the index with the files. A file that is
  completely staged is therefore missing from the changed files and has no mark in the
  file tree.
- `LineAnnotation` in `nelix-core/src/text_annotations.rs` can reserve blank rows, but
  only below a line, so rows above the first line need something new.
- `compare` in `nelix-term/src/handlers/open_files.rs` shows a conflict with the disk as
  a plain text diff.
- `Tree::recalculate` in `nelix-view/src/tree.rs` gives all splits in a row the same size.
- `render_bufferline` in `nelix-term/src/ui/editor/drawing.rs` doesn't remember where it
  drew each name, and cuts off the names that don't fit.
- `nelix-loader` has folders for config, cache and data, but none for state.
- The file tree draws its rows in `nelix-term/src/ui/file_tree/drawing.rs`, always with an
  arrow before a folder. `icons::folder` adds a filled icon after it if `nerd-fonts` allows
  that, by default only in Kitty, Ghostty and WezTerm.
- The keys of the tree are fixed, in `nelix-term/src/ui/file_tree.rs`. It already has `h`
  `j` `k` `l`, `a`, `r`, `d`, `D`, `y`, `x`, `p`, `s`, `S` and `v`, but no `o`.

### Keys

These are free today, except `Space g`. They can still change while building.

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `Space g g` | Changed files | `Space g o` | Keep ours in a conflict |
| `Space g d` | Side-by-side diff | `Space g t` | Keep theirs |
| `Space g h` | History of the file | `Space g a` | Keep both |
| `Space g b` | Blame for the line | `]n` / `[n` | Next / previous conflict |
| `Space g s` / `Space g S` | Stage the change / the file | `Alt-j` / `Alt-k` | Move lines down / up |
| `Space g r` / `Space g R` | Unstage the change / the file | `Space o` | Recent files |
| `Space g u` | Undo the change | `Ctrl-w` with `<` `>` `+` `-` `=` | Resize splits / make them equal |

### 9.1 Git review

- [x] **9.1.1** Add a module to `nelix-vcs` that runs the `git` program in the background (D29).
  - It needs a trusted workspace, because a repository can make `git` start other programs. Otherwise it says how to trust the workspace.
  - Find `git` with `nelix_loader::tools::which`. If it is missing or fails, show why in plain words.
  - Completed: 2026-12-26 in #42
  - Notes: `nelix-vcs/src/git/program.rs`.
- [x] **9.1.2** Turn `Space g` into the git menu (D30) and add a key for undoing a change.
  - Update `finding-things.md` and mention the moved key in the changelog.
  - Completed: 2026-12-26 in #42
- [x] **9.1.3** Show the author, date, commit and message for the current line in a popup (D31).
  - Blame knows the committed text only. Map the line through `DiffHandle` first, and say so if the line isn't committed yet.
  - From the popup, a key opens the diff of the file in that commit. This part needs 9.2.3.
  - Completed: 2026-12-26 in #42
  - Notes: `gix` does the blame. In a repository with 8,000 commits, most lines take a few milliseconds and the slowest 2.3 seconds. Closing the popup stops it.
- [x] **9.1.4** Stage and unstage one change or a whole file (D28).
  - The marks in the gutter compare with the last commit, but staging has to compare with the index. A change can be staged in part.
  - Stage the text of the buffer, not the file on disk, and don't save the file (D38). Give `git` the bytes that saving would write, with the same encoding and line endings. `git hash-object -w --stdin --path` followed by `git update-index` does this and applies filters.
  - New and deleted files, and a repository without a commit, have to work too.
  - Completed: 2026-12-26 in #42
  - Notes: Taking a line out of the staged text compares three texts: the last commit, the staged one and the buffer (`diff/partial.rs`).
- [x] **9.1.5** Show what is staged in the gutter, the changed files and the file tree.
  - Staged changes stay visible, but look different. `status` has to compare the last commit with the index too.
  - Completed: 2026-12-26 in #42
- [x] **9.1.6** Color merge conflicts in the file, go between them, and keep ours, theirs or both (D34).
  - Find the markers in `nelix-core` as a pure function, including the `diff3` style with the original text. Ignore incomplete ones.
  - Each choice is one step in the undo history. Staging the file marks it as resolved.
  - Completed: 2026-12-26 in #42
- [x] **9.1.7** Document it in a new page of the book, `git.md`.
  - Completed: 2026-12-26 in #42

### 9.2 Side-by-side diff

- [x] **9.2.1** Let two splits line up: filler rows where one side has fewer lines, and scrolling together (D33).
  - Soft wrap, inline diagnostics and folds change the height of a line, so filler has to be counted in rows on the screen.
  - Completed: 2026-12-26 in #42
  - Notes: `side_by_side.rs` in `nelix-core` decides where blank rows go, `comparison.rs` in `nelix-view` keeps both sides in step.
- [x] **9.2.2** Open the diff of the current file with the last commit, with changed lines and words colored.
  - The left side is read-only and has syntax colors. The right side is the normal buffer, and the diff follows as it is edited.
  - `]g` and `[g`, undo and staging work in it. Closing one side ends the diff.
  - Add theme colors with fallbacks for themes that don't set them.
  - Completed: 2026-12-26 in #42
  - Notes: In a file of 50,000 lines with 2,000 changes, scrolling and stepping through a search take 5 to 8 ms for each key, and typing no longer than without the comparison. Opening it takes 0.15 seconds, or almost a second if soft wrap wraps every line.
- [x] **9.2.3** Pick an older commit from the history of the file to compare with (D32).
  - The history follows renames, and loads in the background.
  - Completed: 2026-12-26 in #42
- [x] **9.2.4** Fold what didn't change, on both sides at the same time.
  - Completed: 2026-12-26 in #42
- [x] **9.2.5** Show the diff in one column where the terminal is too narrow for two.
  - Completed: 2026-12-26 in #42
- [x] **9.2.6** Use it for "Compare" when another program changed a file (D10), instead of the plain text diff.
  - Completed: 2026-12-26 in #42
- [x] **9.2.7** Document it in the book, and update `outside-changes.md`.
  - Completed: 2026-12-26 in #42

### 9.3 Polish

- [x] **9.3.1** Resize splits with keys and by dragging the line between them, and make them equal again.
  - Store a share for each split, not a number of columns, so sizes survive a resized terminal and the file tree. Keep a smallest size.
  - Completed: 2026-12-26 in #42
- [x] **9.3.2** Highlight all matches of a search and show which one is selected and how many there are (D37).
  - Search the visible lines for the highlights. Count in the background, and stop at a limit in huge files.
  - Completed: 2026-12-26 in #42
- [x] **9.3.3** Click a name in the buffer line to go to it, and scroll the line so the current file is always visible.
  - Completed: 2026-12-26 in #42
- [x] **9.3.4** Move the selected lines up or down.
  - Works with a count, several selections and folds, and on a last line without a line ending. Undo takes back a repeated move step by step.
  - On macOS, some terminals type a character for Option keys. Check it and write it in the book.
  - Completed: 2026-12-26 in #42
- [x] **9.3.5** Add a picker for recent files that remembers them after a restart (D36).
  - Add a state folder to `nelix-loader`. Several running editors share the list, so save it without losing what another one wrote.
  - Leave out deleted files, the current file and files that `git` opens, such as commit messages. Limit the length.
  - Completed: 2026-12-26 in #42
  - Notes: In `~/.local/state/nelix`, or `%LocalAppData%\nelix` on Windows.
- [x] **9.3.6** Show folders in the file tree with an open or closed folder icon instead of an arrow (D39).
  - Use outlined icons in one color, such as `\u{f114}` and `\u{f115}` of Nerd Fonts, and line up the names of files and folders without the column of the arrow.
  - Terminals without these symbols would show boxes, so they keep the arrows. Make it easy to find out that `nerd-fonts` turns the icons on.
  - Completed: 2026-12-26 in #42
- [x] **9.3.7** Complete the letter keys of the file tree (D40).
  - `o` opens a file, or opens and closes a folder, like `Enter`.
  - `c` copies, like `y`. `q` closes the tree. `P` goes to the folder around the selected item.
  - `W` closes all folders. `E` opens everything in the selected folder, without ignored files and up to a limit, because folders are only read when they open.
  - `]g` and `[g` go to the next and previous file that changed in git.
  - The keys that exist keep their meaning. Show letters first in the help (`?`) and in the book.
  - Completed: 2026-12-26 in #42
- [x] **9.3.8** Document these in the book, and in the tutor where they help beginners.
  - Completed: 2026-12-26 in #42

**Done when**

- Reviewing, undoing and staging every change in a file works from the keyboard on Linux, macOS and Windows.
- Staging never loses unsaved text or something that was staged before.
- Blame, history and diffs work without the `git` program, and nothing freezes the editor.
- Scrolling a side-by-side diff and stepping through a search meet the D6 targets.
- Everything in the file tree can be reached without the arrow keys, and opened without `Enter`.
- No setting was added.

## M10: Package managers

**Goal:** people can install and update Nelix with the package manager they already
use.

**Where we are now:** a release only publishes on GitHub. `cargo xtask release-files`
still writes the Homebrew formula and the winget manifests, and dry runs install from
them. `publish-homebrew.sh` and `publish-winget.sh` in `.github/scripts` are written
but not used. #32 has the steps of `release.yml` that ran them, and the instructions
for the setup and for withdrawing a release that were in `docs/releases.md`.

- [ ] **10.1** Publish to our own Homebrew tap from the release workflow. This needs a `homebrew-nelix` repository and a deploy key.
- [ ] **10.2** Open the winget pull request from the release workflow. This needs a fork of `microsoft/winget-pkgs` and a token.
- [ ] **10.3** Add both to the readme, the home page, the install page and `docs/releases.md`.

**Done when**

- One tag updates GitHub, Homebrew and winget, and a failed channel can be run again.
- `brew install` and `winget install` work on a clean computer.

## Beta

`26.12`, the last version of 2026. It gets Nelix into people's hands before the
first proper release, and has a normal version number. It is published on GitHub only, with an install
script for Linux and macOS and downloads for every platform.

- [x] **B.1** Do the one-time setup in [docs/releases.md](docs/releases.md#set-up-once).
  - Completed: 2026-12-26
- [x] **B.2** Publish `26.12` through the M6 pipeline.
  - Completed: 2026-12-26, prepared in #37
  - Notes: The macOS builds had to be started three times, because GitHub had no free runner.
- [ ] **B.3** Sort what people report into what has to be fixed before the first proper release and what can wait. Urgent fixes go out as `26.12.1` and so on.

## First release

The first proper release, in 2027. Starts when the beta is out and M1 to M9 are done.

- [ ] **R.1** Set the version to the release month, and remove the notes about the beta from the readme, the home page and the install page.
- [ ] **R.2** Run a release candidate through the M6 pipeline and use it daily for two weeks.
- [ ] **R.3** Fix what that finds, then publish.

## Out of scope

These aren't planned. Adding one means changing this roadmap first.

- A plugin system or scripting language
- A graphical version outside the terminal
- Installing language toolchains such as Rust, Go or Java
