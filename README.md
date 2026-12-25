<div align="center">

<h1><img alt="Nelix" width="640" src="logo.svg"></h1>

**A post-post-modern modal text editor.**

[![PR check](https://github.com/MorneVenter/nelix/actions/workflows/pr-check.yml/badge.svg?branch=master)](https://github.com/MorneVenter/nelix/actions)

</div>

Nelix, short for *neo helix*, is a modal, terminal-based text editor written in
Rust. You select first, then act: every command works on a selection you can
already see.

# Features

- Vim-like modal editing with a selection-first model
- Multiple selections
- Built-in language server support, set up with one key press for common languages
- A menu for every setting, theme and key binding
- Debug adapter support
- Smart, incremental syntax highlighting and code editing via tree-sitter

# Getting started

Nelix is currently installed [from source](./book/src/building-from-source.md):

```sh
git clone https://github.com/MorneVenter/nelix
cd nelix
cargo install --path nelix-term --locked
```

This builds the `nlx` command. Follow the guide above to set up the runtime
files, then run `nlx --health` to check your setup and `nlx --tutor` for an
interactive introduction.

# Documentation

Read the documentation at <https://morneventer.github.io/nelix/>. Its source is in
[`book/src`](./book/src/SUMMARY.md). Good places to start are the [usage guide](./book/src/usage.md), the
[keymap](./book/src/keymap.md) and [configuration](./book/src/configuration.md).

To work on Nelix itself, see [CONTRIBUTING.md](./docs/CONTRIBUTING.md) and the
[architecture overview](./docs/architecture.md).

# Roadmap

See the [roadmap](./ROADMAP.md) for planned features and their progress.

# License

Nelix is licensed under the [Mozilla Public License 2.0](./LICENSE).

Nelix is an independent project derived from
[Helix](https://github.com/helix-editor/helix) (MPL-2.0). It is not affiliated
with or endorsed by the Helix project.
