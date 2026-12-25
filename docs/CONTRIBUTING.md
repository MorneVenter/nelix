# Contributing

Thanks for helping with Nelix. The [roadmap](../ROADMAP.md) lists what is planned and
what is out of scope. For anything that isn't on it, open an issue before you start, so
that we can agree on the approach. [What we aim for](vision.md) explains how we decide.

## Get started

You need Git, a C compiler and [Rust](https://rustup.rs). Then run:

```sh
git clone https://github.com/MorneVenter/nelix
cd nelix
cargo run -- README.md
```

The first build downloads and compiles about 300 grammars for syntax highlighting. Set
`NELIX_DISABLE_AUTO_GRAMMAR_BUILD=1` to skip that when you don't need highlighting or
indentation.

- The [overview of the code](architecture.md) says what is where.
- To see what the editor does, add `log::info!` and start it with
  `cargo run -- -v --log nelix.log`. Follow the file with `tail -f nelix.log`. More
  `v`s give more detail.
- If `rust-analyzer` comes from rustup, run `rustup component add rust-analyzer` in the
  repository, because the project chooses its own toolchain.
- To add a language, follow the
  [language guide](../book/src/guides/adding_languages.md).

## Before you open a pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --features integration -- -D warnings
cargo test --workspace
cargo integration-test
```

If you changed one of these, run its check too:

| Changed | Run |
| --- | --- |
| Commands, default keys, settings, `nlx --help` or `languages.toml` | `cargo xtask docgen` |
| The book | `cargo xtask docs-check` |
| `runtime/queries` | `cargo xtask query-check` |
| Indent queries | `cargo xtask indent-check` |
| Highlight queries | `cargo xtask highlight-check` |
| Themes | `cargo xtask theme-check` |

If people will notice the change, add a line to `CHANGELOG.md`. If it completes a step
of the roadmap, tick it there.

## Tests

`cargo test --workspace` runs the unit tests and the examples in the documentation of
the code. `cargo integration-test` runs the editor and presses keys. A change in how the
editor behaves needs one of those. The
[existing tests](../nelix-term/tests/test) are good examples, and the
[helpers](../nelix-term/tests/test/helpers.rs) do most of the work.

Set `NELIX_LOG_LEVEL=debug` to see the log of a test. If tests fail on macOS with "Too
many open files", run `ulimit -n 10240` first.

## Documentation

The [book](../book/src/SUMMARY.md) becomes the
[documentation site](https://morneventer.github.io/nelix/). Read [how we
write](writing.md) before you change it. It is short.

To see your changes, install [mdBook](https://rust-lang.github.io/mdBook/) with
`cargo install mdbook@0.5.4 --locked`. Then run this and open <http://localhost:3000>:

```sh
mdbook serve book
```

Don't edit the files in `book/src/generated`. `cargo xtask docgen` makes them from the
code: the lists of keys, commands, settings, languages and options.

The site shows the documentation of the latest release. The development version, from
`master`, is at [/master](https://morneventer.github.io/nelix/master/).

CI also checks links and spelling:

```sh
mdbook build book
python3 .github/scripts/check-site.py   # links, add --external for other sites
typos                                   # spelling, from `cargo install typos-cli`
```

If `typos` complains about a word that is right, add it to `_typos.toml`.

## Rust version

Nelix uses the latest stable Rust, and doesn't support older versions. To update it,
change both of these:

- `toolchain.channel` in `rust-toolchain.toml`, which CI uses too
- `workspace.package.rust-version` in `Cargo.toml`
