---
name: add-language
description: Add a language to Nelix or improve an existing one - languages.toml entries, tree-sitter grammars, language servers, and highlight, indent, textobject, injection, locals, tags, rainbow or fold queries. Use for wrong highlighting or indentation, a missing file type, or a new language server.
---

# Add or improve a language

`book/src/guides/adding_languages.md` is the reference, with one guide per query type beside it. Read the guide for each query type you touch.

## New language

1. Add `[[language]]` to `languages.toml`, next to similar languages: `name`, `scope`, `file-types`, `comment-tokens`, `indent`, and `language-servers` if there is one.
2. For a new server, add `[language-server.<name>]`. Use the command its own documentation gives.
3. Add `[[grammar]]` with `source = { git = "...", rev = "<full commit hash>" }`. Check that the grammar's license allows use.
4. Build only this grammar while working. In a scratch config directory, not the user's, put `use-grammars = { only = ["<name>"] }` in `languages.toml`, or build all of them with `cargo run -- --grammar fetch` and `cargo run -- --grammar build`.
5. Write `runtime/queries/<name>/highlights.scm`, then `indents.scm`, `textobjects.scm`, `folds.scm` and `injections.scm`. A few correct patterns are better than many guessed ones.

## Let Nelix install its tools

The languages under `[[language]]` in `nelix-tools/tools.toml` can be switched on in the settings menu. To add one:

1. Check the license of each tool, and that it can be downloaded from its own publisher for every platform.
2. Add the `[[tool]]` entries and the `[[language]]` entry with the best option first. The header of the file explains the format.
3. Run `cargo xtask tools-update <tool>` for the checksums, then `cargo xtask tools-check <tool>`, which installs the tool and starts it.
4. If the default server isn't first in `language-servers` in `languages.toml`, change that, so that nothing has to be written to the user's config.

## Fixing a query

1. Reproduce it with a small file.
2. See which capture wins: `cargo xtask highlight-check --dump <language> <file>`.
3. Read the real syntax tree in the editor with `:tree-sitter-subtree` and `:tree-sitter-highlight-name`. Don't guess node names.
4. Add a fixture that fails, then fix the query.

## Fixtures

Highlights go in `tests/query/highlights/<language>/<topic>.<ext>`. A comment under a line asserts the winning capture at the caret's column:

```rust
    invokeit();
//  ^ @function
```

Indentation goes in `tests/indent/<language>.<ext>`: correctly indented code covering the usual constructs. A comment such as `^ 4` asserts that pressing Enter at the caret's column gives 4 columns of indentation; add `eof` to test as if the file ended there. `xtask/src/main.rs` documents the format.

## Check

```sh
cargo xtask query-check <language>
cargo xtask highlight-check <language>
cargo xtask indent-check <language>
cargo xtask docgen
```

These need the grammar built. If its host can't be reached, say the queries are unchecked. If other languages inherit from the ones you changed, run the checks without a language argument.
