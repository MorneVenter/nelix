# Coming from Vim

Most of what your fingers know works: `h` `j` `k` `l`, `w` `b` `e`, `i` `a` `o`, `u`,
`/`, `:w`. This page is about the rest.

## What is different

**The order is turned around.** In Vim you say `dw`: delete a word. In Nelix you say
`wd`: select a word, delete it. Every movement selects what it moves over, and every
action works on the selection. There is no operator waiting for a motion, so `d`, `c`
and `y` happen at once.

**Several selections replace several features.** You use them where Vim has
`:s///g`, visual block mode, `cgn` with `.`, and many macros.

**`v` extends.** Select mode is like visual mode, but you need it only to combine
movements. A single movement already selects.

**`f` and `t` cross lines.** They aren't limited to the current line.

**Less to configure.** Language servers, syntax trees, pickers, a file tree, surround,
comments and git marks are built in. There is no Vimscript and there are no
plugins. Settings are in a [menu](./configuration.md) and one file.

## Change text

| To | Vim | Nelix |
| --- | --- | --- |
| Delete a word | `dw` | `wd` |
| Change a word | `cw` | `ec` |
| Change the word around the cursor | `ciw` | `miwc` |
| Delete a character | `x` | `d` |
| Delete a line | `dd` | `xd` |
| Delete three lines | `3dd` | `3xd` |
| Copy a line | `yy` | `xy` |
| Change a line | `cc` | `xc` |
| Delete to the end of the line | `D` | `t`, `Enter`, `d` |
| Change to the end of the line | `C` | `t`, `Enter`, `c` |
| Change inside parentheses | `ci(` | `mi(c` |
| Delete a function | `daf` with a plugin | `mafd` |
| Redo | `Ctrl-r` | `U` |
| Repeat the last insertion | `.` | `.` |
| Repeat `f` or `t` | `;` | `Alt-.` |
| Format the selection | `=` | `=` |
| Join lines | `J` | `J` |
| Change upper and lowercase | `~`, `gu`, `gU` | `~`, `` ` ``, `` Alt-` `` |
| Comment lines | `gcc` | `Ctrl-c` |
| Complete | `Ctrl-n` | `Ctrl-x`, or wait for it |

`t` and `Enter` select up to the line break. `gl` goes to the end of the line without
selecting. `.` repeats what you typed in insert mode. It doesn't repeat `d` or other
commands.

## Search and replace

| To | Vim | Nelix |
| --- | --- | --- |
| Search | `/` | `/` |
| Search for the word under the cursor | `*` | `miw*n` |
| Replace in the file | `:%s/old/new/g` | `%sold`, `Enter`, `cnew`, `Esc` |
| Replace in some lines | `:s/old/new/g` | Select them, then `sold`, `Enter`, `cnew`, `Esc` |
| Replace a name everywhere | A plugin | `Space r` |
| Remove the highlight | `:noh` | Not needed |
| Delete the lines that match | `:g/old/d` | `%`, `Alt-s`, `Kold`, `Enter`, `xd` |

`s` selects each match inside the selection. `c` then changes them all while you
type. `,` returns to a single selection.

## Move

| To | Vim | Nelix |
| --- | --- | --- |
| Start of the line | `0` | `gh` |
| First character that isn't a space | `^` | `gs` |
| End of the line | `$` | `gl` |
| Last line | `G` | `ge` |
| Line 42 | `42G` | `42G` or `:42` |
| Matching bracket | `%` | `mm` |
| Next paragraph | `}` | `]p` |
| Center the line | `zz` | `zz` |
| Back and forward | `Ctrl-o`, `Ctrl-i` | `Ctrl-o`, `Ctrl-i` |
| Any word on the screen | A plugin | `gw` |

There are no named marks. `Ctrl-s` saves the place you are in the
[jumplist](./moving-around.md#the-jumplist), and `Space j` lists those places.

## Text objects and pairs

`mi` selects inside an object and `ma` around it. The letters after it are mostly the
ones you know, such as `w`, `p`, `(` and `"`. There are also `f` for a function, `t`
for a type, `a` for an argument and `c` for a comment. See [text
objects](./editing.md#text-objects).

Pairs work as with vim-surround, but start with `m`:

| To | vim-surround | Nelix |
| --- | --- | --- |
| Put quotes around a word | `ysiw"` | `miwms"` |
| Change `(` to `[` | `cs([` | `mr([` |
| Delete the quotes | `ds"` | `md"` |

## Visual block mode

There isn't one. Press `C` to add a cursor on the next line, as often as you need,
and then move and type as usual. All cursors do the same. In a table, `Alt-s` splits
a selection into its lines.

## Registers and macros

`"a` chooses register `a`, as in Vim: `"ay` copies to it and `"ap` pastes from it.

- The system clipboard isn't used unless you ask: `Space y` copies to it and `Space p`
  pastes from it. `"+` works as well.
- `Q` starts and stops recording a macro and `q` plays it, the other way around from
  Vim.
- Deleting copies, as in Vim. `Alt-d` deletes without copying.

See [Registers and macros](./registers.md).

## Files and windows

| To | Vim | Nelix |
| --- | --- | --- |
| Open a file | `:e file` | `:o file`, or `Space f` to search |
| Next buffer | `:bn` | `gn` or `:bn` |
| Close a buffer | `:bd` | `:bc` |
| Split | `:sp`, `:vs` | `:sp`, `:vs`, or `Ctrl-w s`, `Ctrl-w v` |
| Reload a file | `:e!` | [By itself](./outside-changes.md), or `:reload` |
| Browse files | `:Ex` | `Space e` |
| Quickfix list | `:copen` | `Space /`, `Space d` and other [lists](./finding-things.md) |
| Run a shell command | `:!make` | `:sh make` |
| Fold and unfold | `za` | `zf` |

## The cursor

The cursor is a block in every mode, because it is also a selection of one
character. For a line in insert mode, change `cursor-shape` in the
[settings](./editor.md#editorcursor-shape-section):

```toml
[editor.cursor-shape]
insert = "bar"
```
