# Your first hour

This guide is for people who have never used a modal editor. You need Nelix
[installed](./install.md), a terminal, and about an hour. You don't have to learn it
all today: after the first two parts you can already get work done.

## How to read the keys

| Written as | Means |
| --- | --- |
| `w` | Press the W key |
| `W` | Hold Shift and press W. Capital letters are different commands |
| `gd` | Press `g`, let go, then press `d` |
| `Ctrl-s` | Hold Ctrl and press S |
| `Space f` | Press the space bar, let go, then press `f` |
| `:w` | Type `:`, then `w`, then press Enter |

## Open, change, save, quit

In most editors, a letter key types a letter. In Nelix, letter keys are commands
until you say that you want to type. That is what *modal* means: the keys do
something else in each mode.

- **Normal mode** is where you start. Keys move, select and change text.
- **Insert mode** is for typing. Press `i` to enter it and `Esc` to leave it.

Try it:

1. In a terminal, go to a folder where you can make a mess, and start Nelix with a
   file that doesn't exist yet:

   ```sh
   nlx shopping.txt
   ```

2. Press `i`. In the bottom left corner, `NOR` changes to `INS`.
3. Type a few lines:

   ```text
   apples and pears
   bread
   milk and milk
   coffee
   ```

4. Press `Esc`. You are back in normal mode.
5. Type `:w` and press Enter. This writes the file.
6. Type `:q` and press Enter. This quits.

You have made your first edit. Four things to remember when you are lost:

- **`Esc` gets you back to normal mode.** Pressing it too often does no harm.
- **`u` undoes** the last change, and `U` does it again.
- **`:q!` quits without saving.**
- **Waiting helps.** After the first key of a longer command, such as `g` or `Space`,
  a window shows which keys can come next.

> [!TIP]
> The mouse works too: click to move the cursor, drag to select, scroll to look
> around.

## Move around

Open the file again with `nlx shopping.txt`. The arrow keys move the cursor, and so do
`h` (left), `j` (down), `k` (up) and `l` (right). Those four are under your fingers,
which is why people learn them, but there is no hurry.

These are faster:

| Keys | Go to |
| --- | --- |
| `w`, `b` | The next word, the word before |
| `e` | The end of the word |
| `gh`, `gl` | The start of the line, the end of the line |
| `gg`, `ge` | The top of the file, the last line |
| `Ctrl-d`, `Ctrl-u` | Half a screen down, half a screen up |

A number first repeats a command: `3w` goes three words ahead.

You may have noticed that `w` leaves the word colored. It is now *selected*, and
that is the most important idea in Nelix.

## Select, then act

An action works on what is selected. So you first select, look at what you have, and
then say what to do with it. When nothing seems to be selected, the one character
under the cursor is.

| Keys | Select |
| --- | --- |
| `w`, `e`, `b` | A word |
| `x` | The whole line. Press it again to add the next one |
| `%` | The whole file |
| `v` | Nothing yet, but after this every movement makes the selection longer. `Esc` stops that |
| `;` | Only the cursor again |

| Keys | Act on the selection |
| --- | --- |
| `d` | Delete it |
| `c` | Change it: delete it and start typing |
| `y` | Copy it ("yank") |
| `p` | Paste after it |
| `>`, `<` | Indent it, unindent it |

Now combine them in your shopping list:

1. Go to `bread` with `gg` and `j`. Press `x` to select the line, then `d`. The
   line is gone.
2. Press `p`. It is back, one line lower: deleted text is copied too.
3. Press `gg`, then `e`. The word `apples` is selected. Press `c`, type `cherries`
   and press `Esc`.
4. Press `u` until everything is as it was.

There are also several ways to start typing:

| Keys | Type |
| --- | --- |
| `i`, `a` | Before the selection, after it |
| `I`, `A` | At the start of the line, at its end |
| `o`, `O` | On a new line below, on a new line above |

## Change many places at once

You can have more than one selection, and everything you do happens at each of them.

1. Press `%` to select the whole file.
2. Press `s`, type `and` and press Enter. Now every `and` is selected.
3. Press `c`, type `or` and press Enter if you like, then `Esc`. All of them changed.
4. Press `,` to go back to one cursor.

`C` adds a cursor on the line below. Press `gg`, then `C` three times, then `I`, and
type `- ` to turn four lines into a list. Press `Esc` and `,` when you are done.

This is how you rename and replace in Nelix. You see all the places before you change
them.

## Find text and files

| Keys | Do |
| --- | --- |
| `/` | Search in this file. Type, then press Enter. `n` is the next match, `N` the one before |
| `Space f` | Find a file by a part of its name |
| `Space /` | Search in all files of the project |
| `Space b` | Go to another file that is open |
| `Space e` | Show the file tree |

To try these, start Nelix in a folder with a few files:

```sh
cd path/to/a/project
nlx .
```

Inside a list, `Up` and `Down` move, `Enter` opens and `Esc` closes. See
[Find things](./finding-things.md).

## Make it yours

Press `Space ,` for the settings. Choose a theme you like on the Themes page: the
editor shows each one as you move through the list. `/` searches all settings, and
`Esc` closes the menu.

Open a source file in Python, TypeScript or another [common
language](./language-setup.md), and Nelix offers to set up its tools. Choose **Set
up** to see mistakes while you type and to jump to definitions with `gd`.

## What next

- Run `nlx --tutor` for exercises that you do in the editor itself. It covers most
  keys in small steps.
- Press `Space ?` to search all commands and see their keys.
- Keep a few keys from [Select and edit](./editing.md) beside you, and add one
  or two a day. The ones that pay off first are `mi(` to select inside parentheses
  and `gw` to jump to any word on the screen.

Everybody is slow for the first few days. Then it turns around.
