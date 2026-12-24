# Installing Nelix

Nelix is not in any package manager yet. You can:

- [build it from source](./building-from-source.md), which also gives you the
  latest development version, or
- use one of the [packages this repository can produce](./package-managers.md):
  a Nix flake, a Debian package or an AppImage.

To take full advantage of Nelix, also install the language servers for your
preferred programming languages. See [language support](./lang-support.md) for
the servers that are configured by default.

## Pre-built binaries

When a release is available, its binaries are on the
[GitHub Releases page](https://github.com/MorneVenter/nelix/releases).
The tarball contents include an `nlx` binary and a `runtime` directory.
To set up Nelix:

1. Add the `nlx` binary to your system's `$PATH` to allow it to be used from the command line.
2. Copy the `runtime` directory to a location that `nlx` searches for runtime files. A typical location on Linux/macOS is `~/.config/nelix/runtime`.

To see the runtime directories that `nlx` searches, run `nlx --health`. If necessary, you can override the default runtime location by setting the `NELIX_RUNTIME` environment variable.
