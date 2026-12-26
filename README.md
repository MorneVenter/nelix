<div align="center">

<h1><img alt="Nelix" width="640" src="logo.svg"></h1>

**A text editor for the terminal that works straight after install.**

[![PR check](https://github.com/MorneVenter/nelix/actions/workflows/pr-check.yml/badge.svg?branch=master)](https://github.com/MorneVenter/nelix/actions)

</div>

![Nelix with the file tree on the left and a Rust file on the right, in which every use of one name is selected](./book/src/images/editor.png)

In Nelix, you select first and then act, so you always see what a command will change.

- **Edit in many places at once.** Every command works with several selections.
- **Work with code.** Go to definitions, complete, rename and format. Nelix installs what
  it needs for 15 common languages, and asks first.
- **Find your way.** Search files, text and symbols, browse the file tree, and fold what
  you don't need.
- **Set it up in a menu.** Every setting, theme and key is there, with an explanation.
- **Keep your work.** Open files follow changes by other programs, and nothing is
  overwritten without asking.

# Get started

Nelix is in beta. It is ready to try, but expect some rough edges, and please
[report](https://github.com/MorneVenter/nelix/issues) what goes wrong.

On Linux and macOS:

```sh
curl -fsSL https://github.com/MorneVenter/nelix/releases/latest/download/install.sh | sh
```

On Windows, [download the archive](https://morneventer.github.io/nelix/install.html#archives)
and unpack it. There are also
[packages for Debian and others](https://morneventer.github.io/nelix/install.html).

Then run `nlx --tutor`. It teaches the basics in half an hour.

# Documentation

Everything is at **<https://morneventer.github.io/nelix/>**. Good places to start:

- [Your first hour](https://morneventer.github.io/nelix/first-hour.html)
- [Coming from Vim](https://morneventer.github.io/nelix/from-vim.html)
- [All keys](https://morneventer.github.io/nelix/keymap.html)

To help with Nelix, read [CONTRIBUTING.md](./docs/CONTRIBUTING.md).

# Roadmap

See the [roadmap](./ROADMAP.md) for planned features and their progress.

# License

Nelix is licensed under the [Mozilla Public License 2.0](./LICENSE).

Nelix is an independent project derived from
[Helix](https://github.com/helix-editor/helix) (MPL-2.0). It is not affiliated
with or endorsed by the Helix project.
