# languages.toml

`languages.toml` tells Nelix about languages and the programs that go with them. You
rarely need it: for common languages, Nelix [sets everything up](./language-setup.md)
and writes this file for you. Use it for other language servers, for formatters, and
for options that the settings menu doesn't have.

## Where it is

1. Nelix has a [built-in one](https://github.com/MorneVenter/nelix/blob/master/languages.toml)
   with every language it knows.
2. Yours is in the [config directory](./configuration.md#config-files), such as
   `~/.config/nelix/languages.toml`.
3. A project can have one in `.nelix/languages.toml`, if you
   [trust](./workspace-trust.md) it.

Each adds to the one before. Write only what is different. This makes no other change
to Rust than its line length:

```toml
[[language]]
name = "rust"
text-width = 100
```

After you edit a file, run `:config-reload`.

## Recipes

### Use another formatter

A formatter gets the text on its standard input and writes the result to its standard
output. It is used instead of the language server.

```toml
[[language]]
name = "python"
auto-format = true
formatter = { command = "black", args = ["--quiet", "-"] }
```

If it needs the name of the file, use an [expansion](./command-line.md#expansions):

```toml
[[language]]
name = "typescript"
formatter = { command = "prettier", args = ["--stdin-filepath", "%{buffer_name}"] }
```

### Use another language server

Define the server and give its name to the language.

```toml
[language-server.pylsp]
command = "pylsp"

[[language]]
name = "python"
language-servers = ["pylsp"]
```

### Change an option of a language server

What goes under `config` is in the documentation of the server.

```toml
[language-server.rust-analyzer.config]
check.command = "clippy"
```

### Use several language servers

The first one in the list that can do something does it. Problems, completions, code
actions and symbols come from all of them together.

To give a server only some of the work, use `only-features` or `except-features`. This
takes formatting from one and everything else from the other:

```toml
[language-server.efm]
command = "efm-langserver"

[[language]]
name = "typescript"
language-servers = [
  { name = "typescript-language-server", except-features = ["format"] },
  { name = "efm", only-features = ["format"] },
]
```

These are the [names of the features](#features-of-language-servers).

### Do something each time you save

Language servers offer actions such as sorting the imports. These run in this order
before the file is formatted and saved:

```toml
[[language]]
name = "typescript"
code-actions-on-save = ["source.addMissingImports.ts", "source.organizeImports"]
```

### Use a language for more files

`file-types` replaces the built-in list, so repeat what you want to keep. Text is the end
of the name after the dot, and a `glob` is matched with the path.

```toml
[[language]]
name = "json"
file-types = ["json", "jsonc", { glob = ".prettierrc" }, { glob = "config/*.conf" }]
```

A glob that matches wins from an ending. Always write `/` between folders, also on
Windows. To set the language of one open file, use `:lang json`.

## Languages

Each language starts with `[[language]]`. Only `name` is required for one that Nelix
knows. A new one also needs `scope` and `file-types`.

| Key | What it sets |
| --- | --- |
| `name` | The name of the language |
| `scope` | A name such as `source.js` that identifies the language, or `text.html` for markup |
| `file-types` | [Which files](#use-a-language-for-more-files) are in this language |
| `shebangs` | Programs in the first line of a script that mean this language, such as `["sh", "bash"]` |
| `language-id` | The name that language servers use, if it is another one. [The usual names](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocumentItem) |
| `language-servers` | Names of the [language servers](#language-servers), the most important one first |
| `formatter` | A program that formats the text: `{ command = "…", args = ["…"] }` |
| `auto-format` | Whether to format when saving |
| `code-actions-on-save` | [Actions to run when saving](#do-something-each-time-you-save) |
| `indent` | `tab-width` is the width of a tab, and `unit` what to insert for one level, such as `"  "` or `"\t"` |
| `comment-tokens` | What starts a comment: `"//"`, or a list. The first one is used for new comments |
| `block-comment-tokens` | What starts and ends a comment: `{ start = "/*", end = "*/" }`, or a list |
| `roots` | Files that mark the [root of a project](#the-root-of-a-project), such as `Cargo.lock` |
| `diagnostic-severity` | Show only problems at least this serious: `hint`, `info`, `warning` or `error` |
| `persistent-diagnostic-sources` | Sources whose problems are only checked when you save. Nelix keeps them at the right place while you type |
| `debugger` | The [debug adapter](#debuggers) |
| `grammar` | The name of the [grammar](#grammars), if it isn't the name of the language |
| `injection-regex` | A pattern for names that mean this language inside another one, such as in a Markdown code block |

These replace a setting of the [editor](./editor.md) for this language: `auto-pairs`,
`path-completion`, `rainbow-brackets`, `rulers`, `soft-wrap`, `text-width`,
`word-completion` and `workspace-lsp-roots`.

## Language servers

Each language server has a table with its name.

```toml
[language-server.my-server]
command = "my-server"
args = ["--stdio"]
environment = { MY_SERVER_LOG = "warn" }
timeout = 60
```

| Key | What it sets |
| --- | --- |
| `command` | The program to start. Nelix looks for it among the [tools it installed](./language-setup.md#installed-tools), then in your `PATH` |
| `args` | Its arguments |
| `environment` | Environment variables for it |
| `config` | Its options. Under `format` you can give options for formatting |
| `timeout` | Seconds to wait for an answer. 20 if not set |
| `required-root-patterns` | Start only if one of these files is in the [root of the project](#the-root-of-a-project), such as `["deno.json"]` |

### Features of language servers

These are the names for `only-features` and `except-features`:

`call-hierarchy`, `code-action`, `completion`, `diagnostics`, `document-colors`,
`document-highlight`, `document-links`, `document-symbols`, `format`,
`goto-declaration`, `goto-definition`, `goto-implementation`, `goto-reference`,
`goto-type-definition`, `hover`, `inlay-hints`, `pull-diagnostics`, `rename-symbol`,
`signature-help`, `workspace-command`, `workspace-symbols`

### The root of a project

A language server wants to know where the project starts. Nelix goes up from the file
to the root of the workspace, and takes the *highest* folder that has one of the files
in `roots`.

If that isn't right, for example because a repository has several projects in it, name
the folders in the project's `.nelix/config.toml`. Nelix goes no higher than these:

```toml
[editor]
workspace-lsp-roots = ["services/api", "website"]
```

## Debuggers

`debugger` has the program to start and a few templates, which are the ways to start a
program with it. This is the one for Go, shortened:

```toml
[[language]]
name = "go"

[language.debugger]
name = "go"
transport = "tcp"
command = "dlv"
args = ["dap"]
port-arg = "-l 127.0.0.1:{}"

[[language.debugger.templates]]
name = "source"
request = "launch"
completion = [{ name = "entrypoint", completion = "filename", default = "." }]
args = { mode = "debug", program = "{0}" }
```

| Key | What it sets |
| --- | --- |
| `name` | The name of the adapter |
| `transport` | `stdio`, or `tcp` for an adapter that listens on a port |
| `command`, `args` | The program and its arguments |
| `port-arg` | For `tcp`, the argument with the port. `{}` is replaced by a free one |
| `templates` | `name` is what you see in the menu. `request` is `launch` or `attach`. `completion` are the questions to ask, and `{0}`, `{1}` and so on in `args` are the answers |

## Grammars

A grammar tells Nelix how a language is built up. It comes from a git repository or
a folder.

```toml
[[grammar]]
name = "mylang"
source = { git = "https://github.com/example/tree-sitter-mylang", rev = "a250c4582510ff34767ec3b7dcdd3c24e8c8aa68" }
```

| Key in `source` | What it sets |
| --- | --- |
| `git` | The address of the repository |
| `rev` | The commit or tag to use |
| `subpath` | The folder of the grammar, if it isn't at the top of the repository |
| `path` | A folder on your computer, instead of the other three |

Then get and build it:

```sh
nlx --grammar fetch
nlx --grammar build
```

### Choosing grammars

`use-grammars` limits which ones those commands get and build. Put it at the top of the
file, before any `[[language]]`:

```toml
use-grammars = { only = ["rust", "c", "cpp"] }
```

To leave some out instead, write `use-grammars = { except = ["yaml", "json"] }`.
