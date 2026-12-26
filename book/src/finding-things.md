# Find things

Nelix opens a list for anything there may be many of. Type to filter it, look at the
preview, and press Enter to go there.

| Keys | Choose from |
| --- | --- |
| `Space f` | Files in the project |
| `Space b` | Files that are open |
| `Space /` | Text in all files |
| `Space s`, `Space S` | Functions and types in this file, in the project |
| `Space d`, `Space D` | Problems in this file, in the project |
| `Space o` | Files you had open before, also in earlier sessions |
| `Space g g` | Files you [changed](./git.md) since the last commit |
| `Space j` | Places you [came from](./moving-around.md#the-jumplist) |
| `Space .` | The folder of this file |
| `Space ?` | All commands, with their keys |
| `Space '` | The last list again, where you left it |

`Space F` lists files from the current directory instead of the whole project, which
is the closest folder around you with `.git`, `.svn`, `.jj` or `.nelix` in it.

## In a list

| Keys | What it does |
| --- | --- |
| `Up`, `Down` | Move. `Ctrl-p` and `Ctrl-n` work too |
| `Enter` | Open |
| `Ctrl-s`, `Ctrl-v` | Open in a split below, or on the right |
| `Alt-Enter` | Open, and leave the list on the screen |
| `Ctrl-t` | Hide or show the preview |
| `Esc` | Close |

[The rest](./keymap.md#lists) is on the Keys page.

## Filter

Type parts of what you look for, in any order: `term key def` finds
`nelix-term/src/keymap/default.rs`. Lowercase letters match both cases.

| Type | To find items that |
| --- | --- |
| `key` | Have these letters in this order |
| `'key` | Have exactly this text |
| `^src` | Start with this |
| `.rs$` | End with this |
| `!test` | Don't have this text |

If the list has columns, `%` and the name of a column filter only that one. The start
of the name is enough. `error %path src/` in the list of problems looks for `error`
in files in `src/`, and `%p src/` means the same.

`Ctrl-r` and the name of a [register](./registers.md) insert what is in it.

## Search in all files

`Space /` searches the project while you type. Here you type a
[pattern](./editing.md#patterns), not a filter. You can still limit the files:
`TODO %path .rs !tests` finds `TODO` in Rust files outside `tests`.

To search for the selection, press `*` first, then `Space /` and Enter.

Files that you changed but didn't save are searched as you see them.

## What is left out

`Space f` and `Space /` leave out hidden files and files that git ignores. You can
change that under [file picker](./editor.md#editorfile-picker-section), or add names to
a file called `.ignore` in the project, which works like `.gitignore`.

`Space .` shows everything, one folder at a time. To create, move and delete files, use
the [file tree](./file-tree.md).
