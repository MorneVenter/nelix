# File tree

<img src="images/file-tree.png" width="1094" height="548" alt="The file tree beside the editor. Files have marks for new and changed, and one folder is open.">

`Space e` opens a tree of your files beside the editor, with the current file
selected. Press it again to close the tree. It is closed when Nelix starts.

The tree shows the workspace: the closest folder around you with `.git`, `.svn`, `.jj` or
`.nelix` in it, or else the one you started Nelix in. If the current file is in another workspace, you get
that one. The tree follows the file you are editing, and shows changes that other
programs make.

## Moving between the tree and the editor

`Space e` goes to the tree if it is open. `Esc` returns to the editor, and so does
opening a file. The [keys for splits](./keymap.md#window-mode) work too: `Ctrl-w h`
goes from the leftmost split to the tree, `Ctrl-w l` goes back, and `Ctrl-w w`
takes them in turn. `Ctrl-w q` closes the tree while you are in it.

The status line and the selected file are brighter on the side that gets your
keys. `Space` and `:` work in the tree as they do in the editor.

The tree is on the left. To have it on the right, or in a window over the text that
closes when you open a file, change where it is:

```toml
[editor]
file-tree-position = "right" # or "floating"
```

On the right, `Ctrl-w l` goes to the tree and `Ctrl-w h` goes back.

If the terminal is too narrow to show both, the tree covers the editor until you
return to it.

## Keys

These work while you are in the tree. Press `?` to see them.

| Keys | What it does |
| --- | --- |
| `j`, `k`, `Down`, `Up` | Move down or up |
| `l`, `Right` | Open the folder or file, or go into an open folder |
| `h`, `Left` | Close the folder, or go to the folder around it |
| `o`, `Enter` | Open the file, or open or close the folder |
| `s`, `S` | Open the file in a split below, or on the right |
| `P` | Go to the folder around the item |
| `W` | Close all folders |
| `E` | Open everything in the selected folder, except what git ignores |
| `gg`, `G` | Go to the first or last item |
| `]g`, `[g` | Go to the next or previous file that changed in git |
| `Ctrl-d`, `Ctrl-u` | Move half a page down or up |
| `PageDown`, `PageUp` | Move a page down or up |
| `/` | [Filter](#filtering) |
| `.` | Hide or show hidden and ignored files |
| `a` | Create a file, or a folder if the name ends in `/` |
| `r` | Rename |
| `v` | Mark or unmark, to work on several items |
| `c`, `y` | Copy |
| `x` | Cut |
| `p` | Paste into the selected folder, or beside the selected file |
| `d` | Move to the trash |
| `D` | Delete permanently |
| `Y` | Copy the path to the clipboard |
| `<`, `>` | Make the tree narrower or wider |
| `?` | Show the keys |
| `q` | Close the tree |
| `Esc` | Clear the filter, or return to the editor |

With the mouse, click a file or folder to open it, scroll, and drag the border to
change the width.

## What the tree shows

Folders come first. Files that are open in the editor are bold and have the same
marks as in the status line, such as `[+]` for unsaved changes. Hidden files and
those that git ignores are dimmed.

Files and folders have icons in Kitty, Ghostty and WezTerm. Elsewhere, folders have an
arrow. To get icons in another terminal, choose a [Nerd Font](https://www.nerdfonts.com) in its settings and turn the icons on. Do this
inside tmux too:

```toml
[editor]
nerd-fonts = "always"
```

The right column shows what you changed since the last commit in git. A folder has a mark
if something in it does.

| Mark | Meaning |
| --- | --- |
| `+` | New |
| `~` | Changed |
| `>` | Renamed |
| `-` | Something in here was deleted |
| `x` | Merge conflict |
| `✓` | All changes in it are [staged](./git.md#stage-changes) |

## Filtering

Press `/` and type part of a name. Only the files that match are left, with their
folders, also those in folders that you haven't opened. Move with `Up` and `Down`.
`Enter` keeps the filter and returns to the keys of the tree, where `Enter` opens
the file. `Esc` clears the filter.

Files that git ignores are never found this way. Hidden files are, unless you hid
them with `.`.

## Working with files

`a` and `r` ask for a name, which may contain folders: `new/list.md` creates `new`
if it isn't there, and renaming to `../list.md` moves a file up.

To copy or move, press `y` or `x`, go to another folder and press `p`. A copy that
lands beside the original gets a new name.

Mark several items with `v` to copy, cut, move to the trash or delete them
together. If some of them fail, Nelix says which, and does the others.

Files that are open stay open when you rename or move them, with their unsaved
changes. Language servers that support it update imports.

Nelix asks before it:

- replaces something that is already there
- deletes anything permanently
- moves a file with unsaved changes to the trash

There is no trash when you use Nelix over SSH, so `d` asks whether to delete
permanently there.
