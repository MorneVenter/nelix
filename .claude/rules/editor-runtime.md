---
paths:
  - "nelix-term/**/*.rs"
  - "nelix-view/**/*.rs"
  - "nelix-event/**/*.rs"
---

# Editor state, events and async work

## Never block the event loop

Key handling, commands, hooks and rendering all run on it.

- Don't wait there for a language server, a process, the network or slow disk access. Existing `block_on` calls are debt, not precedent.
- From a command, run a future with `cx.jobs.callback(...)` and apply the result in the callback. From a background task, return to the main loop with `job::dispatch(...)`, or `job::dispatch_blocking(...)` in synchronous code such as `finish_debounce`.
- If later keys must act on the result, as after `|sort<ret>`, use `cx.jobs.foreground.start(...)`. It holds back input until the program is done and lets the user stop it. Code that runs several commands or keys in a loop must check `foreground.is_running()` after each one and `defer` the rest.
- To act once everything is saved, as `:wq` does, use `cx.after_writes(...)`. It may run its closure after the command has returned.
- Handle replies from a debug adapter with `editor.on_debugger_reply(...)`, which drops them if the session or the stop they are about is over.
- Create, copy, move and delete files with `FileOperation`, which already does this and keeps documents and language servers up to date.
- `Document::syntax` waits for the background parser, for up to a second after an edit. When drawing, use `Document::recent_syntax`.
- Send to a handler's channel with `nelix_event::send_blocking`, not tokio's `blocking_send`.

## State may have changed when a result arrives

- Capture `DocumentId` and `ViewId`, never references. When the result arrives, look both up again and return quietly if either is gone. `doc!(editor, &id)` and `doc_mut!(editor, &id)` panic on a missing document; use `editor.document(id)` and `editor.document_mut(id)`.
- If the result holds positions or edits, compare `doc.version()` with the version it was made for, and drop it if they differ.
- Apply a workspace edit that was waited for with `Editor::apply_edit_for`, which checks every document it changes.
- While the completion menu is open, the text may hold a preview that is undone later. Make edits from a callback inside `once_menu_closed` and `edit_outside_completion` in `handlers/completion.rs`.
- When a newer request replaces an older one, cancel the older with a `TaskController` and `cancelable_future`. `handlers/document_highlight.rs` shows the whole pattern.

## Edits and history

- Change text only through a `Transaction` and `doc.apply(&transaction, view.id)`. Build it for all selections at once; edits made one by one invalidate each other's positions.
- Outside insert mode, the editor commits an undo step after each key event. Code that edits from a callback runs outside that, so it must call `doc.append_changes_to_history(view)` itself.
- A document can be open in several views. Keep per-view state keyed by `ViewId`, and map stored positions through the `ChangeSet` when the text changes.

## Events and handlers

- React to something happening with a hook in `nelix-term/src/handlers`, rather than a call added to unrelated code.
- Use a plain `register_hook!` for quick work. Use an `AsyncHook` for debouncing, state or slow work.
- Hooks run on every matching event, so check whether the feature is enabled first, and return `Ok(())` early.
- A new event type must also be registered in `nelix-term/src/events.rs`.

## Interface

- Draw through the `Component` trait, and only inside the `area` you were given. Handle an area too small to draw in.
- Compute in event handlers and store the result. `render` runs every frame, so keep it cheap and free of side effects.
- Take styles from `editor.theme` with scopes documented in `book/src/theme-scopes.md`, never fixed colors.
