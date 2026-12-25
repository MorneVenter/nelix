# Code with language servers

A language server finds mistakes, completes code and knows where everything is defined.
Nelix can [set one up for you](./language-setup.md), or use one that you installed. After
that, it starts by itself when you open a file of its language.

## What you can do

| To | Use |
| --- | --- |
| Complete code | Type, or press `Ctrl-x` in insert mode |
| See the parameters of a function | Type `(` after its name |
| Read the documentation | `Space k` |
| Go to the definition | `gd` |
| Go to the declaration, type or implementation | `gD`, `gy`, `gi` |
| List where it is used | `gr` |
| Select every use in this file | `Space h` |
| Go to the next or previous problem | `]d`, `[d` |
| List the problems in this file, or in the project | `Space d`, `Space D` |
| Fix a problem or change the code | `Space a` |
| Rename everywhere | `Space r` |
| Find a function or type in this file, or in the project | `Space s`, `Space S` |
| Format the file, or the selection | `:format`, `=` |

What works depends on the server. After `gd`, `Ctrl-o` brings you back.

## Format when you save

Open the settings with `Space ,`, go to **Languages**, press `Enter` on the language and
turn on **Format when saving**.

## Problems

A mark beside the line shows that there is a problem, and the message is at the end of
the line. To see more of it below the line, use the [settings for
problems](./editor.md#editorinline-diagnostics-section).

`:yank-diagnostic` copies the message, for example to search for it.

## Extra hints

Turn on `lsp.display-inlay-hints` to show types and names of parameters between the
code, and `lsp.auto-document-highlight` to highlight the other uses of the name under the
cursor. All of these are under [language servers](./editor.md#editorlsp-section) in the
settings.

## When something is wrong

- `nlx --health rust` shows whether Nelix finds the server for a language.
- The status line has a spinner while a server is busy. A large project can take a
  few minutes the first time.
- `:lsp-restart` starts the server again. `:lsp-stop` stops it.
- `:log-open` shows what went wrong. Start Nelix with `nlx -v` to get more in the log.
- `[⚠]` in the corner means that the [workspace isn't trusted](./workspace-trust.md).

To use another server, several at once, or options of a server, see
[languages.toml](./languages.md#language-servers).
