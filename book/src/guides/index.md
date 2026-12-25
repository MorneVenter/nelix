# How to help

Nelix is made by the people who use it. You don't have to be a programmer to improve
it.

## Without writing code

- **[Report a bug](https://github.com/MorneVenter/nelix/issues).** Say what you did, what
  you expected and what happened. Add the version from `nlx --version`. If you can,
  add the end of the log, which `:log-open` opens. Look through it first: it can
  contain names and paths from your projects.
- **Improve this documentation.** The pencil at the top of each page opens it on
  GitHub, where you can change it and send the change. Read [how we
  write](https://github.com/MorneVenter/nelix/blob/master/docs/writing.md) first. It is
  short.
- **Say what is missing.** The
  [roadmap](https://github.com/MorneVenter/nelix/blob/master/ROADMAP.md) has what is
  planned, and what isn't going to happen.

## Without knowing Rust

- **[Add a language](./adding_languages.md)**, or improve its colors, indentation or
  folds. These are small text files, and there are guides for each.
- **Add a [theme](../themes.md).** Put it in `runtime/themes`, or in
  `runtime/themes/third-party` if it comes from another project, with its author and
  license in a comment. `cargo xtask theme-check` checks it.

## In the code

Read the [contributing
guide](https://github.com/MorneVenter/nelix/blob/master/docs/CONTRIBUTING.md) and the
[overview of the
code](https://github.com/MorneVenter/nelix/blob/master/docs/architecture.md). For
anything that isn't on the roadmap, open an issue before you start, so that you don't
do work that won't be used.
