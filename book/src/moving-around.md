# Move around

This page is about moving inside a file. To open another one, see [Find
things](./finding-things.md).

## In a file

| Keys | Go to |
| --- | --- |
| `w`, `e`, `b` | The next word, its end, the word before |
| `W`, `E`, `B` | The same for long words, which end only at a space |
| `f` or `t` and a character | That character, or just before it. `F` and `T` look back |
| `gh`, `gs`, `gl` | The start of the line, its first character, its end |
| `gg`, `ge` | The first line, the last line |
| `42G` or `:42` | Line 42 |
| `Ctrl-d`, `Ctrl-u` | Half a page down, half a page up |
| `gt`, `gc`, `gb` | The top, middle and bottom of the screen |
| `mm` | The matching bracket |
| `g.` | The last change you made |

`Alt-.` repeats the last `f`, `t`, `]` or `[`.

`zz` scrolls the line to the middle of the screen, `zt` to the top and `zb` to the
bottom. `Z` does the same as `z` but stays active until `Esc`, so `Zjjj` scrolls three
lines.

## To any word on the screen

Press `gw`, and every word on the screen gets a label of two letters. Type the label
to go there. In select mode, this extends the selection to that word.

## Search

`/` searches forward and `?` backward. The view follows while you type. Press Enter to
stay, or `Esc` to return to where you were. Then `n` goes to the next match and `N` to
the one before. All matches on the screen are marked, and the status line shows which one
you are at and how many there are. `Esc` in normal mode hides the marks until you search
again.

`*` takes the selection as the search, so `miw*` and then `n` finds the next use of the
word under the cursor.

To replace what you find, use [several selections](./editing.md#several-selections).
To search in all files, use [`Space /`](./finding-things.md).

## Through code

`]` goes to the next one and `[` to the previous one:

| Second key | Goes to |
| --- | --- |
| `f`, `t`, `a`, `c`, `T`, `e`, `x` | A function, type, argument, comment, test, entry or element |
| `p` | A paragraph |
| `d` | A problem that a language server found |
| `g` | A [change since the last commit](./git.md) |
| `n` | A [merge conflict](./git.md#merge-conflicts) |

So `]f` is the next function and `[d` the previous problem. `]D` and `]G` go to the
last one in the file, `[D` and `[G` to the first.

With a [language server](./lsp.md), `gd` goes to the definition of a name and `gr` shows
where it is used. `Space s` lists the functions and types in the file.

## The jumplist

Before a large move, such as a search, a definition or another file, Nelix remembers
where you were and what was selected.

| Keys | What it does |
| --- | --- |
| `Ctrl-o` | Go back |
| `Ctrl-i` or `Tab` | Go forward again |
| `Ctrl-s` | Remember this place yourself |
| `Space j` | Choose from a list of all places |

Each split has its own list. `ga` goes back to the last file you looked at, and `gm`
to the last one you changed.
