---
name: add-command
description: Add or change a Nelix editor command, either a static command bound to a key or a typable `:` command, including its registration, default key, tests and generated docs. Use when asked for a new command, key binding or `:` command.
---

# Add a command

## 1. Choose the kind

- **Static command**: acts on the selection or view, normally bound to a key. Signature `fn name(cx: &mut Context)`.
- **Typable command**: takes arguments, is used rarely, or manages files and the session. Run as `:name`.

Don't make both unless both are clearly useful. Check first that an existing command, or a selection followed by a command, doesn't already do the job.

## 2. Write the logic

Put text and selection logic in `nelix-core` as a pure function with unit tests, and call it from the command. Put a group of related commands in `nelix-term/src/commands/<topic>.rs`.

A static command that edits text looks like this:

```rust
fn upcase(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let selection = doc.selection(view.id);
    let transaction = Transaction::change_by_selection(doc.text(), selection, |range| {
        let text: Tendril = range.fragment(doc.text().slice(..)).to_uppercase().into();
        (range.from(), range.to(), Some(text))
    });
    doc.apply(&transaction, view.id);
    exit_select_mode(cx);
}
```

- Support `cx.count()` where repeating makes sense, and `cx.register` if it yanks or pastes.
- A motion should extend the selection in select mode. Follow an existing pair such as `move_char_left` and `extend_char_left`.

A typable command runs on every key typed into the prompt, so it must begin with:

```rust
fn reload(cx: &mut compositor::Context, _args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }
```

Return `Err` for failures; the prompt shows the message. If it would discard unsaved work, refuse and offer a `!` variant, as `:quit` and `:quit!` do.

## 3. Register it

- Static: add `name, "Short description",` to `static_commands!` in `commands.rs`, near related commands, with the function in the `commands/<topic>.rs` it belongs to.
- Typable: add a `TypableCommand` to `TYPABLE_COMMAND_LIST` in `commands/typed/list.rs`, with its aliases, `completer` and a `Signature` that states how many arguments and which flags it accepts.

The description appears in the command palette, the key hints and the book.

## 4. Bind a key

Add it to `nelix-term/src/keymap/default.rs`. Consistency matters more than saving a key press: use the existing menus (`g` goto, `m` match, `z` view, `space`, `[` and `]`). Select mode is built from normal mode, so add an override there only if the behavior differs. Never take over a key that is in use unless asked.

## 5. Finish

1. Add an integration test that presses the key or runs the `:` command, including several selections.
2. Run `cargo xtask docgen` and commit the result.
3. Mention it in the guide of the book for its topic, such as `editing.md` or `files-and-splits.md`, and in `CHANGELOG.md`. The lists of keys and commands are generated.
4. Try it in the editor with the `run-nelix` skill.
