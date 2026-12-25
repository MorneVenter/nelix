# Change settings

Nelix works without any configuration. To change something, press `Space ,` or run
`:settings`. This menu has every setting, and also the [themes](./themes.md), the
[keys](./key-bindings.md) and the [languages](./language-setup.md).

## Settings menu

| Key | What it does |
| --- | --- |
| `j`, `k` or the arrows | Go to another setting |
| `Tab`, `Shift-Tab` or `l`, `h` | Go to the next or previous page |
| `/` | Search all pages by name, value or description |
| `Enter` or `Space` | Change the setting |
| `r` | Go back to the default |
| `w` | Save for [this project](#settings-for-a-project), or for yourself again |
| `o` | Open the config file |
| `Esc` | Go back, or close the menu |

The mouse works too. A `*` marks what differs from the default. The text at the
bottom explains the setting and gives its name in the config file.

A change works at once. While you choose from a list or type a value, the editor
already shows the result, and `Esc` brings back the old one.

## Config files

The menu saves to `config.toml` and `languages.toml` in your config directory:

- Linux and macOS: `~/.config/nelix`
- Windows: `%AppData%\nelix`

You can also edit these files yourself. `:config-open` opens `config.toml`. The menu
changes only the setting you edit, and leaves your comments and layout alone.

```toml
theme = "onedark"

[editor]
line-number = "relative"
cursorline = true

[editor.cursor-shape]
insert = "bar"

[editor.file-picker]
hidden = false
```

[Settings](./editor.md) lists everything for `config.toml`. [languages.toml](./languages.md)
has the settings for languages and language servers.

After you edit a file by hand, run `:config-reload`. On Linux and macOS,
`pkill -USR1 nlx` does this for every Nelix that is running.

To try a setting without saving it, use `:set`. It lasts until you close
Nelix:

```text
:set line-number relative
:toggle cursorline
```

To use another file, start Nelix with `nlx --config path/to/config.toml`.

### If there is a mistake in a file

Nelix starts without the value that is wrong and uses the rest. It tells you
which line is wrong, and offers to open the file there or to remove the value.

### If a file is read-only

The menu can't save to it and says so. This is normal with Home Manager on NixOS.
Make the change where the file comes from.

## Settings for a project

A project can have its own `config.toml` and `languages.toml`, in a folder called
`.nelix` at its root. They are added to yours, and win where both set the same
thing. To make them, press `w` in the menu before you change a setting.

Nelix uses these files only if you [trust the workspace](./workspace-trust.md),
because they can start programs.

Nelix also follows [EditorConfig](https://editorconfig.org) files, which set the
indentation and line endings for every editor.
