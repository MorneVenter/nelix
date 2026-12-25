# How we write

This is for the book, the tutorial, the readme, and the text in the editor itself. It
is short on purpose. When in doubt, write what you would say to a colleague who asked.

## Voice

- Write for someone who wants to get something done. Say what to do, then why, if it
  isn't clear.
- Use plain words and short sentences. Many readers don't have English as their first
  language.
- Say "you" for the reader and "Nelix" for the editor. Use the present tense.
- Start with what most people need. Put exceptions after it, or leave them out.
- Don't sell. Leave out "simply", "just", "easy", "powerful" and "blazingly fast".
- Describe Nelix as it is. Plans belong in the [roadmap](../ROADMAP.md).
- Mention Helix only for credit, licensing, the `helix` theme and the guide for people
  who come from it.

## Pages

- A page answers one question, and its title says which: "Set up a language", not
  "Language support".
- Guides are for doing something, reference pages for looking something up. Don't mix
  them. Link from one to the other.
- Say everything once. Link to it from other places.
- Give a heading a fixed address if others link to it: `## Text objects {#text-objects}`.
- Don't leave a `TODO` in a page. Finish it or leave it out.
- When you move or remove a page, add its old address to `[output.html.redirect]` in
  `book/book.toml`.

## Words

Use the same word for the same thing everywhere.

| Write | Not |
| --- | --- |
| normal mode, insert mode, select mode | Normal Mode, INSERT |
| cursor | caret |
| selection | highlight, visual selection |
| copy, or yank where the command is named | cut buffer |
| file, or buffer where it has no file | document |
| split | window, pane, view |
| folder | directory, except in `:` commands |
| setting | option, preference |
| language server | LSP, LSP server |
| menu | popup, dialog |
| press a key, type text | hit, enter |

## Keys

- Put keys in code marks, the way they are pressed: `d`, `D`, `gd`, `Space f`,
  `Ctrl-w v`, `Alt-;`, `Enter`, `Escape`.
- Leave out the space between two letters (`gd`), and use one after a key with a name
  (`Space f`).
- Write a capital letter for Shift: `D`, not `Shift-d`.
- In config files, keys have [other
  names](https://morneventer.github.io/nelix/key-bindings.html), such as `C-w` and
  `ret`. Use those only in config examples.
- Show commands with their colon: `:write`. Use the full name, and mention the short one
  once.

## Examples

- Give an example for anything with more than one part. Make it something a reader
  could really use.
- Try every example before you add it. For keys, use the real editor.
- Say what language a block is in. `cargo xtask docs-check` then checks it:

  | Block | Checked as |
  | --- | --- |
  | ` ```toml ` | `config.toml` or `languages.toml`, for wrong names and values |
  | ` ```toml,theme ` | A theme |
  | ` ```tsq,rust ` | A query for the grammar named after the comma |
  | ` ```sh `, ` ```text ` | Not checked |

- It also checks that every `:` command in the text exists.

## Pictures

- Take screenshots of the real editor with its default theme, at twice the size.
- Describe in the `alt` text what the picture shows, for people who can't see it.
- Use a picture to show what something looks like. Never put text that a reader needs
  only in a picture.

## Text in the editor

- The description of a command starts with a verb and ends with a full stop: "Close the
  current split."
- The description of a setting says what it does for the user, in one or two sentences.
- An error says what went wrong and what to do about it.
