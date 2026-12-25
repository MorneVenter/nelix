# Installing Nelix

> Nelix has no release yet. Until the first one, [build it from
> source](./building-from-source.md). Everything else on this page works from the
> first release on.

| System | Install with |
| --- | --- |
| Linux | The [install script](#install-script), a [Debian package](./package-managers.md#debianubuntumint) or an [AppImage](./package-managers.md#appimage) |
| macOS | [Homebrew](./package-managers.md#homebrew) or the [install script](#install-script) |
| Windows | [winget](./package-managers.md#winget) |
| NixOS | The [flake](./package-managers.md#nix) |

Nelix offers to set up common programming languages when you open one of their
files. See [language support](./lang-support.md).

## Install script

On Linux and macOS, this installs the latest release for your user, or updates it:

```sh
curl -fsSL https://github.com/MorneVenter/nelix/releases/latest/download/install.sh | sh
```

It puts Nelix in `~/.local/lib/nelix` and adds the command `~/.local/bin/nlx`. To
uninstall Nelix, remove both. On Linux, it needs glibc 2.35 or newer, which Ubuntu
22.04, Debian 12 and Fedora 36 have.

## Archives

The [releases page](https://github.com/MorneVenter/nelix/releases) has an archive for
Linux, macOS and Windows, each for x86-64 and Arm. To use one:

1. Unpack it where you want to keep it. Leave the `runtime` directory beside `nlx`,
   because Nelix looks for it there.
2. Add that directory to your `PATH`, or link to `nlx` from a directory that is in it.

Run `nlx --health` to check the result.

## Check a download

`SHA256SUMS` on the releases page lists the checksum of every file. With the
[GitHub CLI](https://cli.github.com/), you can also check that a file was built from
the Nelix repository:

```sh
gh attestation verify <file> --repo MorneVenter/nelix
```
