# Change keys

Open the settings with `Space ,` and go to **Key bindings**. Press `/` to search for a
command, a key or a description. Then:

| Key | What it does |
| --- | --- |
| `Enter` | Replace the keys of the command. Press the new keys, then `Enter` |
| `a` | Add keys, and keep the old ones |
| `d` | Make the keys do nothing |
| `r` | Go back to the default |

Nelix warns you if the keys do something else already.

**Bind a : command** at the top is for commands such as `:write`. Commands without
keys are at the end of the page.

## In the config file

The menu saves to `config.toml`. You can write there yourself as well, and also bind
several commands to one key, or a macro. There is a table for each mode:

```toml
[keys.normal]
C-s = ":write"                          # A : command
"#" = "toggle_comments"                 # A command by its name
ret = ["open_below", "normal_mode"]     # Several, one after the other
A-x = "@x<A-d>"                         # A macro: x, then Alt-d
q = "no_op"                             # Nothing

[keys.insert]
j = { k = "normal_mode" }               # j, then k

[keys.select]
C-s = [":write", "normal_mode"]
```

After you edit the file, run `:config-reload`.

A key can do one of these:

- **A command by its name**, such as `move_char_left`. The names are in the
  [list of commands](./commands.md#static-commands).
- **A `:` command**, with its arguments. In these you can use
  [expansions](./command-line.md#expansions) for the name of the file, the line of the
  cursor and more.
- **A list** of these. They run one after the other.
- **A macro**: `@` and then the keys to press. Keys with a name go between `<` and
  `>`, such as `<ret>` or `<C-s>`. A macro can't be part of a list.

## A menu of your own

Keys inside keys make a menu, like the one for `Space`. This adds one under `+`:

```toml
[keys.normal."+"]
b = ":run-shell-command cargo build"
t = ":run-shell-command cargo test"
```

And this adds to a menu that exists:

```toml
[keys.normal.g]
a = "code_action"

[keys.normal.space]
t = ":run-shell-command cargo test"
```

## How to write keys

Letters, numbers and signs are written as they are, in quotes if TOML needs them:
`a`, `A`, `"?"`, `"+"`. These have a name:

| Key | Write |
| --- | --- |
| Enter | `ret` |
| Escape | `esc` |
| Space | `space` |
| Tab | `tab` |
| Backspace | `backspace` |
| Delete, Insert | `del`, `ins` |
| Arrows | `left`, `right`, `up`, `down` |
| Home, End | `home`, `end` |
| Page Up, Page Down | `pageup`, `pagedown` |
| F1, F2 and so on | `F1`, `F2` and so on |
| `<` and `>` | `lt` and `gt` |
| `-` after a modifier | `minus`, as in `A-minus` |

Put the modifiers in front, with a dash:

| Modifier | Write |
| --- | --- |
| Ctrl | `C-`, as in `C-s` |
| Alt, or Option | `A-`, as in `A-s` |
| Shift | `S-`, as in `S-tab`. For a letter, write the capital instead |
| Command, Windows or Super | `Cmd-`, `Win-` or `Meta-`, which all mean the same |

You can combine them: `C-S-esc`. The last one, and some combinations, work only in a
terminal with the [Kitty keyboard
protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/).
