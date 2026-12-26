# Files and splits

## Open and save

| Type | What it does |
| --- | --- |
| `:o src/main.rs` | Open a file. `Tab` completes the name |
| `:w` | Save. `:w other.txt` saves under another name |
| `:w!` | Save even if a folder has to be created or the file changed on disk |
| `:wa` | Save all files |
| `:q`, `:q!` | Close the split, and Nelix with the last one. `!` drops unsaved changes |
| `:wq` | Save and close |
| `:qa` | Close everything |
| `:n` | Start a new file without a name |
| `:mv new-name.rs` | Rename the file |

To find a file by name, use [`Space f`](./finding-things.md). `Space o` lists the files
of this project that you had open before, also after a restart. `gf` opens the file or
web address that is selected or under the cursor.

From the shell, you can open several files, and go to a line and column:

```sh
nlx README.md src/main.rs:20:5
nlx .               # choose a file in this folder
nlx --vsplit a b    # side by side
git diff | nlx      # edit the output of another program
```

Nelix can also [save by itself](./editor.md#editorauto-save-section).

## Buffers

An open file is called a buffer. It stays open when you go to another file, with its
undo history and unsaved changes.

| Keys | What it does |
| --- | --- |
| `Space b` | Choose an open file |
| `gn`, `gp` | Next, previous |
| `ga` | The last one you looked at |
| `gm` | The last one you changed |
| `:bc` | Close this one |
| `:bco` | Close all others |

To see the open files as tabs at the top, turn on `bufferline` in the
[settings](./editor.md). Click a name to go to it.

## Splits

A split shows two files, or two places in one file, at the same time.

| Keys | What it does |
| --- | --- |
| `Ctrl-w v` | Split, with the new part on the right |
| `Ctrl-w s` | Split, with the new part below |
| `Ctrl-w w` | Go to the next split |
| `Ctrl-w h`, `j`, `k`, `l` | Go to the split on the left, below, above, on the right |
| `Ctrl-w H`, `J`, `K`, `L` | Swap with that split |
| `Ctrl-w q` | Close this split |
| `Ctrl-w o` | Close all others |
| `Ctrl-w >`, `Ctrl-w <` | Make this split wider or narrower |
| `Ctrl-w +`, `Ctrl-w -` | Make it higher or lower |
| `Ctrl-w =` | Make all splits the same size |

`Space w` does the same as `Ctrl-w`, for terminals that use `Ctrl-w` themselves.
`:vs file` and `:sp file` open a file in a new split.

A number before the key says by how much: `10 Ctrl-w >` makes the split 10 columns wider.
You can also drag the line between two splits with the mouse.

Each split has its own cursors, folds and jumplist, even for the same file.

## Shell commands

`:sh` runs a command and shows what it says, for example `:sh cargo build`. `Ctrl-z`
puts Nelix aside and brings back the shell. `fg` returns to Nelix.

To use the output in your text, see [`|` and `!`](./keymap.md#shell-commands).
