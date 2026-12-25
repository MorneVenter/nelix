# Configuration

Nelix works without any configuration. To change something, open the settings
menu with `Space ,` or `:settings`. It has every setting, along with the
[themes](./themes.md), the [key bindings](./remapping.md) and the
[languages](./lang-support.md).

## Settings menu

| Key | Action |
| --- | --- |
| `j` / `k` or the arrows | Move to another setting |
| `Tab` / `Shift-Tab` or `l` / `h` | Next or previous page |
| `/` | Search all pages, by name, value or description |
| `Enter` or `Space` | Change the setting |
| `r` | Go back to the default |
| `w` | Save for this [workspace](#settings-for-a-project) or for yourself |
| `o` | Open the config file |
| `Esc` | Go back, or close the menu |

The mouse works too. A `*` marks what differs from the default, and the text at
the bottom explains the selected setting and gives its name in the config file.

A change takes effect at once. While you choose from a list or type a value, the
editor shows the result, and `Esc` brings back the old one.

## Config files

The menu saves to `config.toml` and `languages.toml` in your config directory:

- Linux and macOS: `~/.config/nelix`
- Windows: `%AppData%\nelix`

You can edit these files yourself as well, with `:config-open` for example. The
menu changes only the setting you edit, and keeps your comments and formatting.
[Editor](./editor.md) lists every setting of `config.toml`, and
[Languages](./languages.md) describes `languages.toml`.

```toml
theme = "onedark"

[editor]
line-number = "relative"
mouse = false

[editor.cursor-shape]
insert = "bar"
normal = "block"
select = "underline"

[editor.file-picker]
hidden = false
```

After editing a file by hand, run `:config-reload`. On Linux and macOS you can
also send the USR1 signal to Nelix: `pkill -USR1 nlx`. To use another file, start
Nelix with `nlx --config path/to/config.toml`.

`:set-option` changes a setting only until you close Nelix.

### Mistakes in a config file

If a value in a config file is wrong, Nelix starts without it and uses the rest.
It tells you which line is wrong and offers to open the file there or to remove
the value.

### Read-only files

If your config files are read-only, as with Home Manager on NixOS, the menu can't
save to them and says so. Make the change where the files come from.

## Settings for a project

A project can have its own `config.toml` and `languages.toml` in a `.nelix`
folder at its root. They are added to yours, and win where both set the same
thing. Nelix uses them only if you [trust the workspace](./workspace-trust.md).

In the menu, press `w` to save to these files instead of yours.
