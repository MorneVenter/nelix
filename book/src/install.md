# Install Nelix

> [!IMPORTANT]
> Nelix is in beta. Expect some rough edges, and keep files you care about in version
> control. Please [report](https://github.com/MorneVenter/nelix/issues) what goes wrong.

| System | Use |
| --- | --- |
| macOS | [Homebrew](#homebrew) or the [install script](#install-script) |
| Windows | [winget](#winget) |
| Debian, Ubuntu, Mint | The [Debian package](#debian-package) or the [install script](#install-script) |
| Other Linux systems | The [install script](#install-script) or the [AppImage](#appimage) |
| NixOS | The [flake](#nix) |

These all come from the Nelix project. Packages anywhere else are made by
volunteers.

When it is installed, [check that it works](#check-that-it-works).

## Install script

This installs the latest release on Linux or macOS, only for you. Run it again to
update.

```sh
curl -fsSL https://github.com/MorneVenter/nelix/releases/latest/download/install.sh | sh
```

It puts Nelix in `~/.local/lib/nelix` and the command in `~/.local/bin/nlx`. To
uninstall Nelix, delete both.

On Linux it needs glibc 2.35 or newer, which Ubuntu 22.04, Debian 12 and Fedora 36
have.

## Homebrew

```sh
brew install morneventer/nelix/nelix
```

## winget

```sh
winget install MorneVenter.Nelix
```

A new version appears here a few days after its release. Until then, use the
[archive](#archives).

## Debian package

Download the `.deb` file for your processor from the
[releases page](https://github.com/MorneVenter/nelix/releases), then install it:

```sh
sudo apt install ./nelix-*.deb
```

It needs Debian 12, Ubuntu 22.04 or newer. For an older system,
[build the package yourself](./building-from-source.md#build-a-debian-package).

## AppImage

Download the AppImage for your processor from the
[releases page](https://github.com/MorneVenter/nelix/releases). Allow it to run,
and put it in a folder that is in your `PATH` under the name `nlx`:

```sh
chmod +x nelix-*.AppImage
mkdir -p ~/.local/bin
mv nelix-*.AppImage ~/.local/bin/nlx
```

## Nix

Nelix has a [flake](https://wiki.nixos.org/wiki/Flakes). This builds and starts it:

```sh
nix run github:MorneVenter/nelix
```

## Archives

The [releases page](https://github.com/MorneVenter/nelix/releases) has an archive
for Linux, macOS and Windows, each for x86-64 and Arm.

1. Unpack it where you want to keep it. Leave the `runtime` folder beside `nlx`,
   because Nelix looks for it there.
2. Add that folder to your `PATH`.

Your system may refuse to open what you downloaded in a browser. The next section
says what to do.

## If macOS or Windows warns you

Nelix isn't signed with a paid Apple or Microsoft certificate, so both systems warn
about files that a browser downloaded. The install script, Homebrew and winget
avoid this. Otherwise, first [check the download](#check-a-download), then allow it.

**On macOS**, the message says that `nlx` can't be opened or that Apple couldn't
check it. Remove the mark that the browser put on the folder:

```sh
xattr -dr com.apple.quarantine path/to/the/unpacked/folder
```

Or try to start `nlx` once, then open System Settings, go to **Privacy & Security**,
and choose **Open Anyway** beside the message about `nlx`.

**On Windows**, a window says "Windows protected your PC". Choose **More info**, then
**Run anyway**. To avoid it, unblock the archive before you unpack it: right-click
it, choose **Properties**, tick **Unblock** and press **OK**.

## Check a download

`SHA256SUMS` on the releases page has the checksum of every file. Compare it with
the output of one of these:

```sh
sha256sum <file>        # Linux
shasum -a 256 <file>    # macOS
certutil -hashfile <file> SHA256  # Windows
```

With the [GitHub CLI](https://cli.github.com/) you can also check that a file was
built by the Nelix repository and nobody else:

```sh
gh attestation verify <file> --repo MorneVenter/nelix
```

## Check that it works

```sh
nlx --health
```

This shows where Nelix keeps its files and what it found on your computer. If your
shell can't find `nlx`, open a new terminal, and check that the folder with `nlx` is
in your `PATH`.

Any modern terminal works. For all colors, use one that supports true color, such as
Alacritty, Ghostty, iTerm2, Kitty, WezTerm or Windows Terminal.

Next, spend [your first hour](./first-hour.md) with Nelix.
