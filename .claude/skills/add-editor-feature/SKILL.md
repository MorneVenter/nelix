---
name: add-editor-feature
description: Design and build a Nelix feature that spans several modules or reacts to editor events, such as background work, language server features, debounced handlers, popups, pickers or new per-document state. Use for anything larger than a single command.
---

# Add an editor feature

## 1. Plan the modules

Read the matching roadmap milestone and its decisions, then write down before coding:

- **Logic**: what can be a pure function in `nelix-core`?
- **State**: does it belong to the editor, a document, or a document in one view? Who clears it when the text, view, server or config changes?
- **Triggers**: which events start it, and does it need debouncing?
- **Output**: a transaction, a decoration, a component or a status message?
- **Default**: what happens for someone who configures nothing?

Find the closest existing feature and follow its shape:

| Feature | Example |
| --- | --- |
| Request to a server on cursor movement, cancelling the old one | `nelix-term/src/handlers/document_highlight.rs` |
| Debounced background work with state | `nelix-term/src/handlers/auto_save.rs` |
| Popup from a server reply | `nelix-term/src/ui/lsp/hover.rs` |
| Picker | `file_picker` in `nelix-term/src/ui/mod.rs`, `nelix-term/src/commands/lsp.rs` |
| Inline text and highlights | `nelix-core/src/text_annotations.rs`, `nelix-term/src/ui/text_decorations` |
| Status line element | `nelix-term/src/ui/statusline.rs` |

## 2. Build from the bottom up

Make each step compile and pass its tests before the next.

1. Pure logic and unit tests in `nelix-core`.
2. State, with methods that keep it valid, in `nelix-view`.
3. The handler in `nelix-term/src/handlers/<feature>.rs`.
4. Commands and interface in `nelix-term`.

## 3. Wire up a handler

- **Synchronous hook only**: write `pub(super) fn register_hooks(handlers: &Handlers)` and call it from `setup` in `nelix-term/src/handlers.rs`.
- **With an `AsyncHook`**, also:
  1. Define the event enum in `nelix-view/src/handlers.rs` or a module below it.
  2. Add its `Sender` to the `Handlers` struct there.
  3. Implement `AsyncHook`: `handle_event` returns the new deadline, and `finish_debounce` does the work through `job::dispatch_blocking`.
  4. Spawn it in `setup` and store the sender.
- **New event type**: declare it with `events!` in `nelix-view/src/events.rs`, or in `nelix-term/src/events.rs` if it needs a command context. Register it in `register()` there, and send it with `nelix_event::dispatch`.

`.claude/rules/editor-runtime.md` has the rules for stale results, cancellation and undo history.

## 4. Check the hard cases

- The document or view closes while work is in flight.
- The text changes before the result arrives.
- Two splits show the same document.
- The server is missing, slow, returns an error, or exits.
- The feature is switched off by `:set` or a config reload while it is active.
- A very large file, or one very long line.
- A terminal too small for the interface.

## 5. Finish

Add integration tests, and update the book and `CHANGELOG.md`. Try it with the `run-nelix` skill, then use `prepare-pr`.
