# Coming from Helix

Nelix began as a copy of Helix and has gone its own way since. Your fingers can
stay as they are: the keys, the selections and most commands are the same. The two are
separate programs with separate files, so you can have both.

## Bring your settings

1. Copy your files. The format is the same.

   ```sh
   mkdir -p ~/.config/nelix
   cp -r ~/.config/helix/*.toml ~/.config/helix/themes ~/.config/nelix/
   ```

   On Windows, copy from `%AppData%\helix` to `%AppData%\nelix`.

2. Start `nlx`. If a setting doesn't exist here, Nelix tells you which line it is on and
   offers to remove it. Everything else still works.

Don't copy the `runtime` folder. Nelix has its own, and the grammars may differ.

## What has another name

| Helix | Nelix |
| --- | --- |
| `hx` | `nlx` |
| `~/.config/helix` | `~/.config/nelix` |
| `.helix` in a project | `.nelix` |
| `HELIX_RUNTIME` | `NELIX_RUNTIME` |
| `~/.cache/helix/helix.log` | `~/.cache/nelix/nelix.log` |

If a project has a `.helix` folder, copy it to `.nelix` and [trust the
workspace](./workspace-trust.md) when Nelix asks.

## What is new

- [Languages set up for you](./language-setup.md): Nelix installs language servers,
  linters and formatters for common languages.
- [A settings menu](./configuration.md) with `Space ,`, also for themes and keys.
- [A file tree](./file-tree.md) with `Space e`, in which you can create, move and delete
  files. The list of files that starts in the current folder is at `Space .`.
- [Folding](./folding.md) with `zf`, `zF` and `zO`.
- [Files that follow other programs](./outside-changes.md). They reload by themselves, and
  you are asked what to do if you changed them too.

The default theme is another one. Choose `helix` in the settings to get the old
colors back, or put this in `config.toml`:

```toml
theme = "helix"
```

## What isn't there

There are no plugins, and none are planned. Nelix builds in what most people need
instead.

The [changelog](https://github.com/MorneVenter/nelix/blob/master/CHANGELOG.md) has
everything that changed.
