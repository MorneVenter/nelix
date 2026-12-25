# Registers and macros

A register is a named place for text. You can forget about them until you want to
keep more than one thing at a time.

## Copy and paste

`y` copies the selection and `d` and `c` cut it. `p` pastes after the selection and
`P` before it. `R` replaces the selection with what you copied.

This stays inside Nelix. To exchange text with other programs, use the system
clipboard:

| Keys | What it does |
| --- | --- |
| `Space y` | Copy the selections to the clipboard |
| `Space p`, `Space P` | Paste the clipboard after or before the selection |
| `Space R` | Replace the selection with the clipboard |

To always use the system clipboard, set `default-yank-register` to `+` in the
[settings](./editor.md).

With several selections, each is copied on its own. When you paste over the same
number of selections, each gets its own text back.

To delete or change text without copying it, use `Alt-d` or `Alt-c`.

## Named registers

Press `"` and a character before a command to use that register:

- `"ay` copies the selection to register `a`.
- `"ap` pastes from register `a`.
- `"ad` deletes the selection and keeps it in register `a`.

In insert mode and in prompts, `Ctrl-r` and a character insert what is in that register.
`:clear-register` empties one, or all of them.

These have a purpose of their own:

| Register | What is in it |
| --- | --- |
| `"` | The text you copied last. Used when you don't choose a register |
| `/` | The last search |
| `:` | The last `:` command |
| `@` | The last macro |
| `+` | The system clipboard |
| `*` | The primary clipboard: on Linux, the text you selected last in any program |
| `_` | Nothing. What you put in it is thrown away |
| `.` | The text of the selections |
| `%` | The name of the file |
| `#` | The number of each selection: 1 for the first, 2 for the second |

You can't write to the last three. `#` can number lines: select them,
split them with `Alt-s`, and use `Ctrl-r #` in insert mode.

## Macros

A macro records the keys you press and plays them again.

1. Press `Q`. The status line shows `[@]`.
2. Do what you want to repeat.
3. Press `Q` again to stop.
4. Press `q` to play it, or `5q` to play it five times.

To keep a macro, record it in a register of your own: `"mQ` records in `m`, and `"mq`
plays it.

Often you don't need a macro. If you can select all the places first, [do it once
at all of them](./editing.md#several-selections).
