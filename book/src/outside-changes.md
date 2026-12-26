# Changes from other programs

Files you have open follow what other programs do to them, such as a formatter,
another editor or `git switch`. This is always on and needs no configuration.

| The file was | Without unsaved changes | With unsaved changes |
| --- | --- | --- |
| Changed or replaced | It is reloaded | Your text stays, marked `[conflict]` |
| Deleted or moved away | Your text stays, marked `[deleted]` | Your text stays, marked `[deleted]` |

A reload keeps your cursors, scroll position and folds. It is a normal change, so
`u` brings back the text from before.

The marks are where `[+]` is otherwise: in the status line, the file tree and the line
with open files.

## Settling a conflict

Nothing is overwritten while a file is marked `[conflict]`. Save it with `:w` to
choose what to keep:

- **Compare** shows the file on the left and your text on the right, like a
  [comparison with a commit](./git.md#compare-side-by-side). Change your text there if you
  like, and save it with `:w` again.
- **Keep mine and overwrite the file** saves your text.
- **Reload from disk and discard mine** takes the text from the file. You can undo it.

You can also skip the choice: `:w!` keeps your text and `:reload` takes the file's.

## Deleted files

`:w` creates a deleted file again. If the file comes back by itself, such as when
you switch back to its git branch, the mark goes away.

If a file was moved, open it at its new place. To move a file and keep it open,
use `:move`.

## Auto-save

[Auto-save](./editor.md#editorauto-save-section) never overwrites a change from
another program and never brings back a deleted file. It leaves the file alone
until you settle it.

## Git and language servers

The change marks in the gutter and the branch name also follow git commands that
you run elsewhere. Language servers hear about the files they asked to watch,
including those you haven't opened.

## How soon changes show up

Most changes show up at once. Some network drives and containers don't tell about
changes, and there Nelix looks every 5 seconds and whenever its terminal window
gains focus. On Windows, the same goes for files that aren't in a repository or
another folder with a `.nelix` folder.
