# Workspace trust

A project can contain files that make Nelix run programs. That is useful in your own
projects, and dangerous in one that you just downloaded. So Nelix asks before it
uses them.

## What is allowed when

A *workspace* is the folder of a project: the closest one around the file that has
`.git`, `.svn`, `.jj` or `.nelix` in it.

| What | Without trust | With trust |
| --- | --- | --- |
| Editing, colors, search, git marks | Yes | Yes |
| Language servers and debug adapters from your own setup | Yes | Yes |
| `.nelix/config.toml` and `.nelix/languages.toml` | No | Yes |
| Programs named in the project's `.git/config`, such as filters | No | Yes |
| [Staging changes](./git.md#stage-changes) | No | Yes |

Some language servers run code from the project by themselves. For example,
rust-analyzer runs build scripts. If you open code that you don't trust at all,
[turn off language servers](#be-more-careful) there too.

## When Nelix asks

If you open a file in a workspace that has something to allow, Nelix asks:

- **Trust** allows it, now and in the future.
- **Never** doesn't, and doesn't ask again. Language servers and debug adapters are off
  here too.
- `Esc` doesn't for now. Nelix asks again the next time you start it.

`[⚠]` in the bottom right corner means that something in this workspace isn't
allowed.

You can change your mind with these commands:

| Command | What it does |
| --- | --- |
| `:workspace-trust` | Trust this workspace |
| `:workspace-untrust` | Forget what you chose |
| `:workspace-exclude` | Don't trust it and never ask |

## If the project's settings change

Nelix remembers what was in `.nelix` when you trusted the workspace. If those files
change later, for example after `git pull`, it doesn't load them and tells you so.
Look at them, then run `:workspace-trust` again. Language servers keep working in the
meantime.

## Be more careful

With these settings, nothing starts in any workspace until you run `:workspace-trust`,
and Nelix never asks. This includes language servers.

```toml
[editor.workspace-trust]
level = "none"
prompt = false
```

## Trust a whole folder

If all your own projects are in one place, you can trust everything in it:

```toml
[editor.workspace-trust]
trusted = ["~/src/mine/*"]
```

> [!WARNING]
> This is weaker. Nelix doesn't notice if a project's settings change, and it also
> trusts whatever you download into that folder later. `:workspace-exclude` still
> works for a single project.

> [!CAUTION]
> `level = "insecure"` trusts every folder on your computer. Any project you open
> can then run programs as you, without a question or a mark. Don't use it.

## Where the choices are kept

There is one small file for each workspace, named after a hash of its path:

- Linux and macOS: `~/.local/share/nelix/workspace_trust`
- Windows: `%AppData%\nelix\workspace_trust`

Only the path, a hash of the files in `.nelix`, and your choice are in it.
