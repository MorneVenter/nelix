# Packages

Nelix is not published to any distribution or third-party package repository
yet. The options below come from the Nelix repository itself.

- [Nix](#nix)
- [Debian/Ubuntu/Mint](#debianubuntumint)
- [AppImage](#appimage)

## Nix

Nelix is available as a [flake](https://wiki.nixos.org/wiki/Flakes) in the
project root:

```sh
nix run github:MorneVenter/nelix
```

Use `nix develop` in a checkout to spin up a reproducible development shell.

## Debian/Ubuntu/Mint

When a release is available, its `.deb` file is on the
[releases page](https://github.com/MorneVenter/nelix/releases). You can also
build the package locally
[from source](./building-from-source.md#building-the-debian-package).

## AppImage

When a release is available, download its [AppImage](https://appimage.org/) from
the [releases page](https://github.com/MorneVenter/nelix/releases).

```sh
chmod +x nelix-*.AppImage # change permission for executable mode
./nelix-*.AppImage # run nelix
```

You can optionally [add the `.desktop` file](./building-from-source.md#configure-the-desktop-shortcut). Nelix must be installed in `PATH` with the name `nlx`. For example:

```sh
mkdir -p "$HOME/.local/bin"
mv nelix-*.AppImage "$HOME/.local/bin/nlx"
```

and make sure `~/.local/bin` is in your `PATH`.
