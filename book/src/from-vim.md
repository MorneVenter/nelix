# Migrating from Vim

- [Delete/Change Commands](#deletechange-commands)
- [Navigation](#navigation)
- [Line Deletes](#line-deletes)
- [Comment lines, Completion, Search](#comment-lines-completion-search)
- [File actions](#file-actions)

Nelix's editing model is strongly inspired from Vim and Kakoune, and a notable
difference from Vim (and the most striking similarity to Kakoune) is that Nelix
follows the `selection → action` model. This means that whatever you are
going to act on (a word, a paragraph, a line, etc.) is selected first and the
action itself (delete, change, yank, etc.) comes second. A cursor is simply a
single width selection.

*Note:* As Nelix is inspired by Vim and [Kakoune](https://github.com/mawww/kakoune), the keybindings are similar but also have some differences. The content of this page is inspired by [Kakoune Wiki](https://github.com/mawww/kakoune/wiki/Migrating-from-Vim).

NOTE: Unlike vim, `f`, `F`, `t` and `T` are not confined to the current line.

## Delete/Change Commands

delete a word:
* vim: `dw`
* nelix: `wd`

change a word:
* vim: `cw`
* nelix: `ec` or `wc` (includes the whitespace after the word)

delete a character:
* vim: `x`
* nelix: `d` or `;d` (`;` reduces the selection to a single char)

copy a line:
* vim: `yy`
* nelix: `Xy` (`X` extends all selections to whole lines)

global replace:
* vim: `:%s/word/replacement/g<ret>`
* nelix: `%sword<ret>creplacement<esc>`

Explanation: `%` selects the entire buffer, `s` opens a prompt for a regex, `<ret>` validates the regex and reduces the selection to each match (hence, all occurrences of word are selected). `c` deletes the selection contents and enter insert mode, replacement is typed and then `<esc>` goes back to normal mode.

## Navigation

go to first line:
* vim: `gg`
* nelix: `gg`

go to last line:
* vim: `G`
* nelix: `ge`

go to line start:
* vim: `0`
* nelix: `gh`

go to line first non-blank character:
* vim: `^`
* nelix: `gs`

go to line end:
* vim: `$`
* nelix: `gl`

jump to matching bracket:
* vim: `%`
* nelix: `mm`

## Line Deletes

delete to line end:
* vim: `D`
* nelix: `vgld` or `t<ret>d`

Note: `v` is used along with `gl` (go to line end), because `gl` does not select text.
`t<ret>` selects "'til" the newline represented by `<ret>`.

delete entire line:
* vim: `dd`
* nelix: `xd`

Note: `x` selects the entire line under the cursor

## Comment lines, Completion, Search

auto complete:
* vim: `C-p`
* nelix: `C-x`

comment lines:
* vim: `gc`
* nelix: `Space-c`

search for the word under the cursor:
* vim: `*`
* nelix: `A-o*n` (if there's a tree-sitter grammar or LSP) or `be*n`

Explanation: if there's a grammar or LSP, `A-o` expands selection to the parent syntax node (which would be the word in our case). Then `*` uses the current selection as the search pattern, and `n` goes to the next occurrence. `b` selects to the beginning of the word, and `e` selects to the end of the word, effectively selecting the whole word.

block selection:
* vim: `C-v`, then expand your selection vertically and horizontally
* nelix: There's no "block selection" mode, so instead you'd use multiple cursors. Expand your block selection vertically by adding new cursors on the line below with `C`, and horizontally using standard movements

search "foo" and replace with "bar" in the current selection:
* vim: `:s/foo/bar/g<ret>`
* nelix: `sfoo<ret>cbar<esc>,`

Explanation: `s` will open a prompt in the command line for a regex, and select all matches inside the selection (effectively adding a new cursor on each match). Pressing enter will then finalise this step, and allow the `c` to change the selections to "bar". When done, go back to normal mode with `<esc>`, and keep only the primary selection with `,` (remove all the additional cursors).

## File actions

select the whole file:
* vim: `ggVG`
* nelix: `%`

reload a file from disk:
* vim: `:e<ret>`
* nelix: files without unsaved changes [reload by themselves](./outside-changes.md). `:reload<ret>` also discards unsaved changes

run shell command:
* vim: `:!command`
* nelix: `:sh command` (or `!command` to insert its output into the buffer)

setting a bookmark (bookmarking a location):
* vim: `ma` to set bookmark with name a. Use `` `a `` to go back to this bookmarked location.
* nelix: there are no named bookmarks, but you can save a location in the jumplist with `C-s`, then jump back to that location by opening the jumplist picker with `<space>-j`, or back in the jumplist with `C-o` and forward with `C-i`

Nelix allows [some limited movement in `insert` mode](./keymap.md#insert-mode) without switching to `normal` mode.

Unlike Vim, under Nelix, the cursor shape is the same (block) in insert mode and normal mode by default.
This can be adjusted in configuration:

```toml
[editor.cursor-shape]
insert = "bar"
```

> TODO: Mention textobjects, surround, registers

