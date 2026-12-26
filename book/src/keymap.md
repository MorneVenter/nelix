# Keys

These are the default keys. To change them, see [Change keys](./key-bindings.md).

`gd` means `g`, then `d`. `Ctrl-w v` means Ctrl and `w` together, then `v`. Capital
letters are typed with Shift. In the tables, **LSP** marks what needs a [language
server](./lsp.md), and **TS** what needs a [language that Nelix knows the syntax
of](./supported-languages.md).

- [Normal mode](#normal-mode)
  - [Move](#movement)
  - [Change text](#changes)
  - [Select](#selection-manipulation)
  - [Select along the syntax](#syntax-tree)
  - [Search](#search)
  - [Shell commands](#shell-commands)
  - [Modes and menus](#modes-and-menus)
- [`g`: go to](#goto-mode)
- [`m`: match](#match-mode)
- [`]` and `[`: next and previous](#unimpaired)
- [`z`: view](#view-mode)
- [`Ctrl-w`: splits](#window-mode)
- [`Space`](#space-mode)
- [`Space g`: git](#git)
- [`Space G`: debugging](#debugging)
- [Select mode](#select--extend-mode)
- [Insert mode](#insert-mode)
- [Lists](#lists)
- [Prompts](#prompt)
- [Completions and other menus](#completion-menu)
- [Windows with text](#popup)

The [settings menu](./configuration.md#settings-menu) and the [file
tree](./file-tree.md#keys) have keys of their own.

## Normal mode

Type a number before a command to repeat it: `3w` moves three words. For commands with
"line number N", the number is the line.

### Move {#movement}

{{#include ./generated/keys.md:movement}}

### Change text {#changes}

{{#include ./generated/keys.md:changes}}
| `.` | Repeat what you typed last in insert mode |  |

### Select {#selection-manipulation}

{{#include ./generated/keys.md:selections}}

### Select along the syntax {#syntax-tree}

{{#include ./generated/keys.md:syntax}}

[How this works](./editing.md#the-syntax-tree)

### Search

{{#include ./generated/keys.md:search}}

A search uses the `/` register, or another one if you choose it first with `"`.

### Shell commands

{{#include ./generated/keys.md:shell}}

### Modes and menus

{{#include ./generated/keys.md:modes}}
| `g`, `m`, `z`, `Z`, `[`, `]`, `Space`, `Ctrl-w` | Open one of the menus below |  |

## `g`: go to {#goto-mode}

{{#include ./generated/keys.md:goto}}

## `m`: match {#match-mode}

{{#include ./generated/keys.md:match}}

After `mi` and `ma` comes the letter of a [text object](./editing.md#text-objects), and
after `ms`, `mr` and `md` a [pair](./editing.md#pairs).

## `]` and `[`: next and previous {#unimpaired}

{{#include ./generated/keys.md:next}}

{{#include ./generated/keys.md:previous}}

## `z`: view {#view-mode}

`Z` opens the same menu and keeps it open until `Esc`, so that you can scroll with
`j` and `k`.

{{#include ./generated/keys.md:view}}

## `Ctrl-w`: splits {#window-mode}

`Space w` opens the same menu.

{{#include ./generated/keys.md:window}}

## `Space` {#space-mode}

{{#include ./generated/keys.md:space}}

## `Space g`: git {#git}

{{#include ./generated/keys.md:git}}

[How to use these](./git.md)

## `Space G`: debugging {#debugging}

{{#include ./generated/keys.md:debug}}

## Select mode {#select--extend-mode}

`v` in normal mode starts it. Movements then make the selection longer. All other keys
do the same as in normal mode, except for these:

{{#include ./generated/keys.md:select}}

## Insert mode

All other keys type text.

{{#include ./generated/keys.md:insert}}

Nelix groups what you type into one step for undo. `Ctrl-s` starts a new step.

## Lists {#lists}

These work in the lists that `Space f`, `Space /` and [others](./finding-things.md)
open. The keys for [prompts](#prompt) work in the line where you type.

| Keys | What it does |
| --- | --- |
| `Up`, `Ctrl-p`, `Shift-Tab` | Go up |
| `Down`, `Ctrl-n`, `Tab` | Go down |
| `PageUp`, `Ctrl-u` | Go up a page |
| `PageDown`, `Ctrl-d` | Go down a page |
| `Home`, `End` | Go to the first or last item |
| `Enter` | Open |
| `Alt-Enter` | Open, and leave the list on the screen |
| `Ctrl-s` | Open in a split below |
| `Ctrl-v` | Open in a split on the right |
| `Ctrl-t` | Hide or show the preview |
| `Esc`, `Ctrl-c` | Close |

## Prompts {#prompt}

These work wherever you type a command, a search or a name.

| Keys | What it does |
| --- | --- |
| `Enter` | Accept |
| `Esc`, `Ctrl-c` | Cancel |
| `Tab`, `Shift-Tab` | Choose the next or previous completion |
| `Ctrl-q` | Stop choosing a completion |
| `Up`, `Ctrl-p`, `Down`, `Ctrl-n` | Go through what you typed earlier |
| `Left`, `Ctrl-b`, `Right`, `Ctrl-f` | Go one character back or forward |
| `Alt-b`, `Ctrl-Left`, `Alt-f`, `Ctrl-Right` | Go one word back or forward |
| `Home`, `Ctrl-a`, `End`, `Ctrl-e` | Go to the start or end |
| `Backspace`, `Ctrl-h`, `Delete`, `Ctrl-d` | Delete the character before or after the cursor |
| `Ctrl-w`, `Alt-Backspace`, `Alt-d`, `Alt-Delete` | Delete the word before or after the cursor |
| `Ctrl-u`, `Ctrl-k` | Delete to the start or end |
| `Ctrl-s` | Insert the word under the cursor of the text |
| `Ctrl-r` and a character | Insert what is in that [register](./registers.md) |

## Completions and other menus {#completion-menu}

| Keys | What it does |
| --- | --- |
| `Tab`, `Down`, `Ctrl-n` | Choose the next item |
| `Shift-Tab`, `Up`, `Ctrl-p` | Choose the previous item |
| `PageDown`, `Ctrl-d` | Go down half a page |
| `PageUp`, `Ctrl-u` | Go up half a page |
| `Enter` | Accept |
| `Ctrl-c` | Close, and undo what the menu inserted |

If you press another key, such as the next letter or `Esc`, the completion that you
chose stays in the text.

While the parameters of a function are shown, `Alt-n` and `Alt-p` go to its other
variants.

## Windows with text {#popup}

These work in the window of `Space k`, for example.

| Keys | What it does |
| --- | --- |
| `PageDown`, `Ctrl-d` | Scroll half a page down |
| `PageUp`, `Ctrl-u` | Scroll half a page up |
| `Esc`, `Ctrl-c` | Close |

Any other key closes the window and does what it always does.
