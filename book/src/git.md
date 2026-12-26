# Review changes with git

Nelix shows what you changed since the last commit, and helps you check, undo and stage
it. `Space g` opens the menu for all of this. To commit, push or switch branches, use
git itself, for example in a shell that `Ctrl-z` brings back.

| Keys | What it does |
| --- | --- |
| `Space g g` | List the files that changed |
| `Space g d` | [Compare](#compare-side-by-side) the file with the last commit, side by side |
| `Space g h` | Compare it with an [older commit](#older-commits) |
| `Space g b` | Show [who changed this line](#who-changed-a-line), and why |
| `Space g s`, `Space g S` | [Stage](#stage-changes) the change, the file |
| `Space g r`, `Space g R` | Unstage the change, the file |
| `Space g u` | Undo the change |
| `Space g o`, `Space g t`, `Space g a` | Keep ours, theirs or both in a [conflict](#merge-conflicts) |
| `]g`, `[g` | Go to the next or previous change |
| `]n`, `[n` | Go to the next or previous conflict |

## See what changed

The marks beside the line numbers compare the text with the last commit, including what
you haven't saved. A green bar is new, a yellow one is changed, and a red line at the
top of a row means that something above it was deleted. Your theme can use other colors.
Changes that are staged have thinner marks.

`Space g u` takes back the change under the cursor. Select several changes first to undo
them all, or press `%` first for the whole file. It is a normal edit, so `u` brings your
text back.

`Space g g` lists files in the whole repository. A file that is staged in part is there
twice, once with `✓ staged`. The [file tree](./file-tree.md) marks the same files.

## Compare side by side

`Space g d` shows the last commit on the left and your file on the right. Lines that are
the same stay next to each other, also while you scroll. Where one side has nothing to
show, it is filled with `╱`.

The right side is the file itself. Edit it as always, and the comparison follows.
`]g` and `[g`, undoing and staging work there too. The left side can't be edited, but you
can copy from it. `Ctrl-w w` goes to the other side.

Long parts that didn't change are [folded](./folding.md). Press `zf` to open a fold on
both sides, or `zO` for all of them.

Press `Space g d` again to end the comparison, or close either side.

If the split is narrower than 100 columns, you get the changes in one column instead:
lines with `-` are from the commit, and lines with `+` are yours. `Ctrl-o` goes back.

### Older commits

`Space g h` lists the commits that changed the file, also from before it was renamed.
Choose one to compare your file with it. Type to filter the list by message, or for
example `%author sam` for commits of one person.

## Who changed a line

`Space g b` shows the last commit that changed the line under the cursor: who made it,
when, and its message. Press `Enter` to see what else it changed in this file. Any other
key closes the window.

In a file with a long history, this can take a moment. You can go on working, which
stops it.

## Stage changes

`Space g s` stages the change under the cursor, or all changes in the selection.
`Space g S` stages the whole file. `Space g r` and `Space g R` take them back out, and
leave your text alone.

Nelix stages the text that you see. You don't have to save first, and staging doesn't
save the file.

A deleted file can be staged too: open it by its old name and press `Space g S`.

Staging uses the `git` program, which can start other programs that a repository asks
for. So it only works in a [workspace that you trust](./workspace-trust.md). Everything
else on this page also works without trust, and without `git` installed.

## Merge conflicts

After a merge with conflicts, the file has both versions in it, one below the other, in
different colors. `]n` goes to the next conflict. Then choose:

| Keys | What stays |
| --- | --- |
| `Space g o` | Ours: the version of the branch you are on |
| `Space g t` | Theirs: the version that is merged into it |
| `Space g a` | Both, ours first |

You can also edit the text yourself, and remove the lines with `<<<<<<<`, `=======` and
`>>>>>>>`. Each choice is one step for `u`. In a rebase, ours and theirs are the other way
around, because git puts your commits on top of the other branch.

When no conflict is left, `Space g S` stages the file. That tells git it is resolved.
