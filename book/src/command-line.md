# The command line

Press `:` to type a [command](./commands.md). This page is about everything you can put
after its name. The same rules apply to `:` commands in [key
bindings](./key-bindings.md).

What you type appears in a window over the text, with completions and help for the
command below it. Searches and other questions use the same window. A search is near the
bottom, so that you can see what it finds. In a very small terminal, and with this
setting, you type in the last line of the screen instead:

```toml
[editor]
command-line = "bottom"
```

## Arguments and quotes

Spaces separate arguments: `:open README.md CHANGELOG.md` opens two files. Put quotes
around an argument with a space in it:

```text
:open 'my notes.txt'
```

| Quotes | What happens inside |
| --- | --- |
| `'…'` or `` `…` `` | Nothing. The text is used as it is |
| `"…"` | [Expansions](#expansions) are filled in |

On Linux and macOS, a backslash before a space keeps the argument together too:
`:open my\ notes.txt`. At the start of an argument, it also stops `'`, `"`, `` ` `` and
`%` from having a special meaning. Anywhere else, and always on Windows, a backslash
is just a backslash.

## Flags

Some commands have flags that change what they do, such as `:sort --reverse` or
`:sort -r`. Type `-` to see them.

`--` ends the flags, so `:open -- -draft.txt` opens a file that starts with a dash.

## Expansions

An expansion is replaced by a value when you press Enter. For example, `:echo
%{buffer_name}` shows the name of the file.

| Write | To get |
| --- | --- |
| `%{name}` | A [variable](#variables) |
| `%sh{command}` | The output of a shell command |
| `%reg{a}` | What is in the [register](./registers.md) `a` |
| `%u{25CF}` | A Unicode character by its number, here `●` |
| `%%` | A percent sign |

Other brackets work as well: `%sh(…)`, `%sh[…]` and `%sh<…>`. This helps if the
command itself has a `}` in it. You can also use `'`, `"` or `|` on both sides.

An expansion can be inside a shell command. This binds a key that shows who last
changed the line:

```toml
[keys.normal.space]
B = ":echo %sh{git blame -L %{cursor_line},+1 %{buffer_name}}"
```

To use a percent sign in a shell command, double it: `:echo %sh{date +'%%H:%%M'}`.

If a shell command takes long, `Esc` stops it and cancels the whole line.

### Variables

| Name | Value |
| --- | --- |
| `buffer_name` | The path of the file from the current directory, or `[scratch]` for a new file |
| `file_path_absolute` | The full path of the file, or the current directory for a new file |
| `cursor_line` | The line of the primary cursor. The first line is 1 |
| `cursor_column` | The column of the primary cursor, counted in characters. The first is 1 |
| `selection` | The text of the primary selection |
| `selection_line_start` | The first line of the primary selection |
| `selection_line_end` | The last line of the primary selection |
| `language` | The language of the file, such as `rust` |
| `line_ending` | The line ending of the file |
| `current_working_directory` | The current directory |
| `workspace_directory` | The closest folder around the current directory with `.git`, `.svn`, `.jj` or `.nelix` |

## Commands with their own rules

**Shell commands**: `:sh`, `:pipe`, `:pipe-to`, `:insert-output` and `:append-output` fill
in expansions, and give everything else to the shell as you typed it, with the quotes.

```text
:sh grep -n "TODO" %{buffer_name}
```

**`:set`** takes the name of a setting and a value. For text, type the text. For
anything else, write JSON:

```text
:set line-number relative
:set scrolloff 10
:set rulers [80, 100]
```

**`:toggle`** switches a setting that is on or off. For other settings, list the values to
go through. Each must be different.

```text
:toggle cursorline
:toggle line-number absolute relative
:toggle rulers [81] [51, 73]
```

**`:lsp-workspace-command`** takes the name of a command and then JSON values, so text
needs double quotes: `:lsp-workspace-command my.command "one" 2`.
