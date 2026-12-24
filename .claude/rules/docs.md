---
paths:
  - "**/*.md"
  - "**/*.rs"
  - "languages.toml"
---

# Documentation

- Update the book in the same change as the behavior: settings in `SETTINGS` (`nelix-view/src/editor/settings.rs`), which generates the tables in `editor.md`, keys in `keymap.md`, `:` commands in `commands.md`, language server features in `lsp.md`.
- Never edit `book/src/generated` by hand. Change the source and run `cargo xtask docgen`.
- Add a line to the unreleased section of `CHANGELOG.md` for anything users notice. Leave out refactors, dependency updates and CI.
- Write for someone using the editor, in plain words and short sentences. Say what it does and how to use it, not how it is built.
- When a change completes a roadmap step, tick it in `ROADMAP.md` as "How to use this document" describes there.
- If you change the crate structure or a core concept, update `docs/architecture.md`.
