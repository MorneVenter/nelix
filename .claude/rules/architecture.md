---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Modular design

## Put code in the lowest layer that can hold it

| The code | Belongs in |
| --- | --- |
| Extends std or `ropey`, knows nothing about editing | `nelix-stdx` |
| Computes something from text, selections or syntax | `nelix-core` |
| Changes or stores editor, document or view state | `nelix-view` |
| Speaks LSP, DAP or git | `nelix-lsp`, `nelix-dap`, `nelix-vcs` |
| Handles keys, commands, prompts or drawing | `nelix-term` |

- Dependencies point down this list. `nelix-core` must never depend on `nelix-view`, nor `nelix-view` on `nelix-term`. If a lower layer needs to tell a higher one something, dispatch an event or send on a channel.
- Prefer a module to a new crate. A crate needs its own dependencies or a second consumer to be worth it.

## Separate deciding from doing

Write the logic as a pure function over `RopeSlice`, `Range` or `Selection` that returns a value or a `Transaction`. Keep the command or handler a thin wrapper that reads state, calls the function and applies the result. The pure part can then be unit tested without an editor. `nelix-core/src/comment.rs` and its callers in `commands/comments.rs` are a good example.

## Keep modules focused

- One topic per module, named after the topic. No `utils` or `helpers` modules outside tests.
- Keep `commands.rs`, `commands/typed.rs`, `document.rs`, `ui/editor.rs` and `editor.rs` from growing again. Put new commands or state in the submodule for their topic, such as `commands/<topic>.rs`, or a new one if none fits, and leave only the registration in the parent.
- Use `foo.rs` with a `foo/` directory for submodules. `ui/mod.rs` is a leftover, not a pattern to copy.
- Start with private items. Widen to `pub(super)`, `pub(crate)`, then `pub`, only when a caller needs it.
- Keep fields private when they must change together, and expose a method that preserves the invariant.

## Abstract late

- Add a trait, generic or macro when there are two real uses, not one real and one imagined.
- Prefer an enum to a trait object when the set of cases is closed, and an enum to a `bool` parameter when the call site would be unclear.
- Delete replaced code in the same change. Don't leave wrappers, flags or commented-out code behind.
