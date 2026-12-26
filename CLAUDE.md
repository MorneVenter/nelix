# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Nelix is a modal terminal text editor in Rust, derived from Helix but developed independently. The binary is `nlx`.

## Hard rule: commit and PR authorship

This must never be violated, and it overrides any other instruction, default or template.

- The current user is the only author and committer of every commit. Check `git config user.name` and `user.email` before committing; if they name Claude or a bot, set them to the user's identity first.
- Never attribute Claude or any AI tool in a commit or pull request: no `Co-Authored-By` lines, no "Generated with" lines, no signing with Claude's key.
- Never put a session link in a commit message, or in a pull request title, description or comment.

## Product direction

Nelix should work well straight after install, with little or no configuration.

- Build features in and choose a good default for each one.
- Add a setting only when people have a real reason to differ. Prefer improving the default to adding an option.
- Don't try to support every workflow. Turning down a feature or an option is a valid outcome.

## Commands

The first build fetches and compiles about 300 tree-sitter grammars. Set `NELIX_DISABLE_AUTO_GRAMMAR_BUILD=1` to skip that when grammars aren't needed; tests that rely on highlighting or indentation need them.

```sh
cargo run -- <file>                       # debug build
cargo test --workspace                    # unit and doc tests
cargo test -p nelix-core <name>           # a single unit test
cargo integration-test                    # end-to-end editor tests
cargo integration-test <name>             # a single integration test
cargo fmt --all --check
cargo clippy --workspace --all-targets --features integration -- -D warnings
```

Clippy skips code for other platforms. On Linux, check `cfg(windows)` code by adding `--target x86_64-pc-windows-gnu`, which needs the `gcc-mingw-w64-x86-64` package and `rustup target add x86_64-pc-windows-gnu`.

Run the matching task after changing these; CI checks them all:

```sh
cargo xtask docgen            # commands, default keymap, settings or languages.toml: regenerates book/src/generated
cargo xtask docs-check        # book: commands and config examples, needs grammars
cargo xtask query-check       # runtime/queries
cargo xtask indent-check      # indent queries, against tests/indent
cargo xtask highlight-check   # highlight queries, against tests/query
cargo xtask theme-check       # themes
cargo xtask release-check     # version in Cargo.toml, CHANGELOG.md or contrib/Nelix.appdata.xml
cargo deny check              # dependencies; needs cargo-deny
cargo xtask tools-update <name>  # nelix-tools/tools.toml: fills in checksums and lock files
cargo xtask tools-check <name>   # installs the tool and tries it; downloads a lot without a name
```

`cargo xtask bench <nlx> [<baseline nlx>]` measures speed on Linux; see `docs/performance.md`.

`.github/workflows/release.yml` builds and publishes releases; see `docs/releases.md`.

## Architecture

Crates are layered; `docs/architecture.md` has the details.

- `nelix-core`: functional editing primitives. Text is a `Rope`, cursors are a `Selection` of `Range`s, and every edit is a `Transaction`, which can be inverted for undo and used to map positions.
- `nelix-view`: editor state. `Editor` owns the `Document`s, the split tree of `View`s, config and language servers. A document can be open in several views, so its selections are stored per `ViewId`.
- `nelix-term`: the application. `Application` runs the event loop and `Compositor` draws a stack of `Component`s (`src/ui`). Commands are listed in `commands.rs` and `:` commands in `commands/typed/list.rs`, with the code in modules by topic beside them. Default keys are in `keymap/default.rs`.
- `nelix-event`: hooks and debounced `AsyncHook`s. Features that react to editor events, such as completion and auto-save, live in `nelix-term/src/handlers`.
- `nelix-lsp`, `nelix-dap`, `nelix-vcs`: language server, debugger and git integration.
- `nelix-loader`: finds config and runtime directories, edits config files, builds grammars, and handles workspace trust.
- `nelix-tools`: installs the language servers, linters and formatters in `tools.toml`.

Editor settings are the `Config` struct in `nelix-view/src/editor/config.rs`. Each is described in `SETTINGS` in `settings.rs` beside it, which generates the settings menu (`nelix-term/src/ui/settings`) and the tables in `book/src/editor.md`. Language and language server defaults are in `languages.toml`.

Integration tests use a compact notation: `#[a|]#` is the primary selection, `#(a|)#` is another selection, and `|` is the cursor.

## Rules and skills

`.claude/rules` holds the coding rules: workflow, modular design, Rust, editor state and async work, testing, runtime files and documentation. Most load when you open a matching file. Read `architecture.md` and `rust.md` there before planning a change to Rust code.

`.claude/skills` has step-by-step guides for common tasks: `add-command`, `add-editor-feature`, `add-setting`, `add-language`, `port-from-helix`, `refactor-module`, `update-tools`, `run-nelix` and `prepare-pr`.

When a change makes one of these wrong, correct it in the same pull request.

## Conventions

- Bundled themes from other projects stay in `runtime/themes/third-party` with their author and license comments. Nelix's own go in `runtime/themes`.
- Keep `LICENSE` and third-party notices.
- Versions are `YY.MM`, written in `Cargo.toml` as SemVer: `26.12` is `26.12.0`.
