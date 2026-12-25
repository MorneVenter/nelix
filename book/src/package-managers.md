# Packages

> Nelix has no release yet. Until the first one, only the Nix flake works.

- [Homebrew](#homebrew)
- [winget](#winget)
- [Debian/Ubuntu/Mint](#debianubuntumint)
- [AppImage](#appimage)
- [Nix](#nix)

These come from the Nelix project. Packages anywhere else are made by volunteers.

## Homebrew

On macOS:

```sh
brew install morneventer/nelix/nelix
```

## winget

On Windows:

```sh
winget install MorneVenter.Nelix
```

A new version appears here a few days after its release.

## Debian/Ubuntu/Mint

Download the `.deb` file for your processor from the
[releases page](https://github.com/MorneVenter/nelix/releases), and install it:

```sh
sudo apt install ./nelix-*.deb
```

It needs Ubuntu 22.04, Debian 12 or newer. For an older system, build the package
[from source](./building-from-source.md#building-the-debian-package).

## AppImage

Download the [AppImage](https://appimage.org/) for your processor from the
[releases page](https://github.com/MorneVenter/nelix/releases).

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

## Nix

Nelix is available as a [flake](https://wiki.nixos.org/wiki/Flakes) in the
project root:

```sh
nix run github:MorneVenter/nelix
```

Use `nix develop` in a checkout to spin up a reproducible development shell.
