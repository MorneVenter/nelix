# Set up a language

Nelix colors and indents [hundreds of languages](./supported-languages.md) by itself.
To find mistakes, complete code, go to definitions and format, it needs a
*language server*: a program that knows one language well. Nelix can install one for
the languages below.

## Languages that Nelix sets up

When you open the first file of one of these languages, Nelix offers to set it
up. Choose **Set up**, and it works a moment later in the files that are open. You
can also do this at any time under **Languages** in the
[settings menu](./configuration.md#settings-menu), with `Enter`.

{{#include ./generated/lang-setup.md}}

Where there are several tools, the first is the default. Press `Enter` on a
language that is on to choose another one, to format files when they are saved, or
to turn the language off.

"Install this first" is what the language itself needs. Nelix doesn't install
that, but the menu tells you if it is missing. Some tools run on Node.js or
Python. Nelix downloads its own copy of those, which other programs don't see.

If you don't want to be asked, choose **Never** when Nelix offers to set up a
language, or turn off `lsp.offer-setup`.

## Installed tools

Nelix downloads a tool only after you turn on a language or accept an update. Each
tool comes from its own publisher over HTTPS, in a version that was tested with
your version of Nelix, and its checksum is verified before it is used.

**Installed tools** on the Languages page shows the versions and how much space
they take. There you can update a tool, go back to the version before (`b`) or
remove it (`d`). New versions come with new versions of Nelix.

The tools are in the `tools` folder of the data directory, which is
`~/.local/share/nelix` on Linux and macOS and `%AppData%\nelix` on Windows.
Behind a proxy, set the `HTTPS_PROXY` environment variable.

If a tool is on your computer more than once, Nelix uses a command that you set
yourself in `languages.toml` first, then the copy it installed, and then the one
in your `PATH`. A tool that you installed another way is therefore found too, and
the menu shows its language as on.

### If it doesn't work

- The Languages page says in the text at the bottom what went wrong.
- `nlx --health python` shows which programs Nelix found for a language.
- There is no build of some tools for Alpine Linux, NixOS or Windows on Arm.
  Install these with your package manager and Nelix will use them.
- Language servers start only in a [trusted workspace](./workspace-trust.md).

## Set up another language

For any other language, install its language server yourself.

1. Find your language in the [languages table](./supported-languages.md). It has the
   command that Nelix looks for.
2. Install that server as its own documentation says, so that the command is in your
   `PATH`.
3. Open a file of that language, or run `:lsp-restart` if one is open.

`nlx --health <language>` shows whether Nelix finds it. To use another server than the
one in the table, [add it to `languages.toml`](./languages.md#language-servers).

If your language isn't in the table at all, see [Add a
language](./guides/adding_languages.md).
