---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Rust

## Errors and panics

- Input from files, users, config, language servers or git must never panic the editor. A crash loses unsaved work. Handle the `None` or `Err`; don't `unwrap()` or index.
- Use `expect("why this holds")` only for a real invariant.
- Use `anyhow` with `.context(...)` in application code, and a `thiserror` enum where callers match on the error.
- Tell the user about failures with `editor.set_error(...)`, or by returning `Err` from a `:` command. Record background failures with `log::error!`. Never print to stdout or stderr while the editor is running; it corrupts the screen.

## Text

- Positions in `nelix-core` are `char` indices into the `Rope`, not bytes and not columns. Convert explicitly, and name variables `_char`, `_byte` or `_line` when more than one kind is in scope.
- Tree-sitter uses bytes. Language servers use line and offset in the server's `OffsetEncoding`; convert with `nelix_lsp::util`.
- Move by grapheme (`nelix_core::graphemes`), not by `char`, for anything the user sees as one character.
- A `Range` is half-open, and may run backwards. Use `from()` and `to()` for its extent and `cursor(text)` for the cursor; don't assume `anchor <= head`.
- Support CRLF. Use `doc.line_ending` rather than writing `"\n"` into a document.
- Take a `RopeSlice` and work on the part you need. Don't turn a whole document into a `String` on a path that runs per key press or per frame.

## Style

- Let `rustfmt` and `clippy -D warnings` decide. Fix a lint rather than adding `#[allow]`; if an allow is justified, scope it to the item and say why.
- Return early with `let ... else` instead of nesting.
- Comments say why, not what. Document public items whose use isn't obvious from the signature; CI fails on broken doc links.
- Every new `unsafe` block needs a `// SAFETY:` comment. Look for a safe way first.
- Code must build on Linux, macOS and Windows. Build paths with `Path` and `nelix_stdx::path`, never by joining strings with `/`.

## Dependencies

- Avoid new ones. Check whether std, the workspace or an existing dependency already covers it, and give the reason in the commit when it doesn't.
- The license must be compatible with MPL-2.0, and the crate maintained. Turn off default features you don't use.
- If more than one crate uses it, declare the version in `[workspace.dependencies]`. Commit `Cargo.lock`, because CI builds with `--locked`.
