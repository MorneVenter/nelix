# Select and edit

Everything you do to text in Nelix has two steps: select it, then act on it. This page
is about both. If this is new to you, begin with [your first hour](./first-hour.md).

## Modes

| Mode | For | Enter it with |
| --- | --- | --- |
| Normal | Moving, selecting and commands | `Esc` |
| Insert | Typing | `i`, `a`, `o`, `c` and others |
| Select | Making a selection longer | `v` |

The status line shows the mode as `NOR`, `INS` or `SEL`.

In select mode, each movement keeps the start of the selection where it is. Use it to
combine movements: `vwwt,` selects two words and then everything up to a comma.

## Select

A movement selects what it moves over: `w` the text up to the next word, `f)` the text
up to and including the next `)`, `t)` the text just before it. Other keys select a
whole thing or change the selection you have:

| Keys | What it does |
| --- | --- |
| `x` | Select the line. Again: add the next line |
| `%` | Select the whole file |
| `miw`, `mi(`, `maf` | Select [a word, what is in the parentheses, a function](#text-objects) |
| `Alt-o` | Select [the larger piece of code around it](#the-syntax-tree) |
| `_` | Leave out the spaces at both ends |
| `;` | Select only the character under the cursor |
| `Alt-;` | Put the cursor at the other end |

## Act

| Keys | What it does |
| --- | --- |
| `d` | Delete |
| `c` | Delete, and type something else |
| `y`, `p`, `R` | [Copy, paste, replace with what you copied](./registers.md) |
| `r` | Replace every character with one that you type |
| `>`, `<` | Indent, unindent |
| `J` | Join the lines |
| `Alt-j`, `Alt-k` | [Move the lines](#move-lines) down or up |
| `~`, `` ` ``, `` Alt-` `` | Switch upper and lowercase, make lowercase, make uppercase |
| `Ctrl-c` | Turn into a comment, or back into code |
| `Ctrl-a`, `Ctrl-x` | Add one to the number under the cursor, or subtract one |
| `=` | Format, if the language server can |
| `\|` | Send the text through a shell command, such as `sort` |

A number before a key repeats it: `3x` selects three lines, and `5Ctrl-a` adds five.
`.` repeats what you typed last in insert mode, at the place where you are now.

[All keys](./keymap.md) has the rest.

## Move lines {#move-lines}

`Alt-j` moves the selected lines down, and `Alt-k` moves them up. `3 Alt-j` moves them by
three lines. With several cursors, each group of lines moves. Closed folds stay closed.

On a Mac, many terminals type a character such as `∆` when you press Option and a letter.
Tell the terminal to use Option as Alt, or as Meta:

- **Terminal**: *Settings → Profiles → Keyboard → Use Option as Meta key*
- **iTerm2**: *Settings → Profiles → Keys → Left Option key: Esc+*
- **Ghostty**: `macos-option-as-alt = true` in its config file
- **Kitty**: `macos_option_as_alt yes` in its config file

## Undo

`u` undoes and `U` does it again. All you type before leaving insert mode is one step.
To make a step in between, press `Ctrl-s` while typing.

Nelix never throws a change away, even if you undo and then do something else. `Alt-u`
goes back through every state the text has had. You can also go back in time:

```text
:earlier 10m
:later 5m
```

## Several selections

With more than one selection, every key works on all of them. This is how to
replace a word, change a list or edit a table. First make the selections:

| Keys | What it does |
| --- | --- |
| `s` | Select every match of a [pattern](#patterns) in the selection |
| `S` | Split the selection where a pattern matches |
| `Alt-s` | Split the selection into lines |
| `C`, `Alt-C` | Add a cursor on the line below, or above |
| `Space h` | Select every use of the name under the cursor, with a language server |
| `v`, then `n` | Add the next match of the last search |

Then check them and drop those you don't want:

| Keys | What it does |
| --- | --- |
| `(`, `)` | Go to another selection. The one you are in is the primary selection |
| `Alt-,` | Drop the primary selection |
| `K`, `Alt-K` | Keep or drop the ones that match a pattern |
| `&` | Line them up in a column |
| `Alt-(`, `Alt-)` | Move each text to the previous or next selection |
| `,` | Keep only the primary selection |

### Replace a word in a file

1. `%` selects the file.
2. `s`, then `\bcolor\b` and Enter, selects each `color` that is a whole word.
3. `c`, then `colour` and `Esc`, changes them.
4. `,` returns to one cursor.

To replace it in a function only, start with `maf` instead of `%`.

### Turn a list of names into quoted strings

1. Select the lines with `x`.
2. `Alt-s` splits them into one selection for each line.
3. `ms"` puts quotes around each.
4. `A`, then `,` and `Esc`, adds a comma to each line.

### Swap two arguments

1. `mia` selects the argument under the cursor.
2. `v`, then select up to the end of the other argument.
3. `S`, then `, ` and Enter, makes a selection of each.
4. `Alt-)` swaps them.

## Patterns

Wherever Nelix asks for a pattern, you can type plain text or a
[regular expression](https://docs.rs/regex/latest/regex/#syntax). Lowercase letters
match both cases. As soon as you use a capital letter, case counts. You can change
that with [`smart-case`](./editor.md#editorsearch-section).

## Text objects

`mi` selects what is inside something and `ma` also what is around it. With the cursor in
`print("hello")`, `mi"` selects `hello` and `ma"` selects `"hello"`.

| Key after `mi` or `ma` | Selects |
| --- | --- |
| `w` | A word |
| `W` | A long word: everything up to a space |
| `p` | A paragraph |
| `(`, `[`, `{`, `<`, `"`, `'` and so on | What is between a pair of these |
| `m` | What is between the closest pair of any kind |
| `f` | A function |
| `t` | A type, such as a class or struct |
| `a` | An argument or parameter |
| `c` | A comment |
| `T` | A test |
| `e` | An entry, such as an item of a list |
| `x` | An element in HTML or XML |
| `g` | Lines that you changed since the last commit |

`f`, `t`, `a`, `c`, `T`, `e` and `x` follow the syntax of the language. The
[languages table](./supported-languages.md) shows where they work.

To move to one instead, press `]` for the next and `[` for the previous, and the same
letter: `]f` goes to the next function. See [moving
around](./moving-around.md#through-code).

## Pairs

| Keys | What it does |
| --- | --- |
| `ms(` | Put parentheses around the selection |
| `mr([` | Replace the parentheses around the cursor with square brackets |
| `md(` | Delete the parentheses around the cursor |
| `mm` | Go to the matching bracket |

Any character works in place of the brackets, and `m` stands for the closest pair:
`mdm` deletes it, whatever it is. A number reaches further out: `2md(` deletes the
second pair around the cursor.

While you type, Nelix closes brackets and quotes for you. Turn that off with
[`auto-pairs`](./editor.md#editorauto-pairs-section).

## The syntax tree

Nelix knows how code is built up: a call has a name and arguments, and a function has
parameters and a body. You can move the selection through those parts.

| Keys | What it does |
| --- | --- |
| `Alt-o` or `Alt-Up` | Select the part around the selection |
| `Alt-i` or `Alt-Down` | Go back to the smaller part |
| `Alt-n` or `Alt-Right` | Select the next part beside it |
| `Alt-p` or `Alt-Left` | Select the previous part beside it |
| `Alt-a` | Select all the parts beside it |
| `Alt-I` | Select all the parts in it |

Take this call, with the cursor on `width`:

<ol class="keys-demo">
<li><kbd>Alt-o</kbd><samp>resize(<mark>width</mark>, height * 2);</samp><p>Select the name.</p></li>
<li><kbd>Alt-n</kbd><samp>resize(width, <mark>height * 2</mark>);</samp><p>Select the argument beside it.</p></li>
<li><kbd>Alt-a</kbd><samp>resize(<mark>width</mark>, <mark>height * 2</mark>);</samp><p>Select all the arguments.</p></li>
</ol>

If there is nothing beside the selection in that direction, Nelix goes on from the part
around it. `:tree-sitter-subtree` shows the tree of the selection.

In insert mode, `Tab` goes to the end of the part you are in, such as out of the
parentheses. In the indentation it indents.
