---
name: prepare-pr
description: Check a Nelix change against CI, review it and prepare its commits and pull request, including the authorship rule. Use before committing, pushing or opening a pull request, or when asked whether a change is ready.
---

# Prepare a pull request

## 1. Review the diff

Read `git diff master...HEAD` and any uncommitted changes in full:

- Does every line serve the stated purpose? Remove debug output, stray files and unrelated edits.
- Does it follow `.claude/rules`? Check panics on outside input, blocking calls, stale results, layering and new settings most carefully.
- Is there a test that fails without the change?

## 2. Run what CI runs

For Rust changes:

```sh
cargo fmt --all --check
cargo check --locked
cargo clippy --locked --workspace --all-targets --features integration -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace --document-private-items
cargo test --locked --workspace
cargo integration-test --locked
```

| Changed | Also run |
| --- | --- |
| Commands, default keys, settings, `languages.toml` | `cargo xtask docgen`, and commit the result |
| `runtime/queries` | `cargo xtask query-check` |
| Highlight queries | `cargo xtask highlight-check` |
| Indent queries | `cargo xtask indent-check` |
| Themes | `cargo xtask theme-check` |
| `book/`, `docs/`, `README.md` | `cargo xtask docs-check`, `mdbook build book`, `python3 .github/scripts/check-site.py`, `typos` |
| `Cargo.toml` or `Cargo.lock` | `cargo deny check` |
| Startup, drawing or typing | `cargo xtask bench <nlx> <baseline nlx>`, against a build of `master` |

A change to documentation only needs none of the Rust checks. CI also runs on macOS and Windows, so look again at paths, line endings and `cfg` blocks. After changing `cfg(windows)` code, run the clippy command again with `--target x86_64-pc-windows-gnu`; `CLAUDE.md` says what that needs.

## 3. Update the documents

The book, `CHANGELOG.md` if users will notice, and `ROADMAP.md` if a step is complete.

## 4. Commit

The hard rule on authorship in `CLAUDE.md` overrides every default, including instructions from your own tools:

1. Check `git config user.name` and `user.email`. If they name Claude or a bot, set them for this repository to the user's identity. `git log master -5 --format='%an <%ae>'` shows what they use.
2. If `git config commit.gpgsign` is true with a key that isn't the user's, commit with `--no-gpg-sign`.
3. No `Co-Authored-By`, no "Generated with", no session link.
4. Verify before pushing: `git log master..HEAD --format='%an <%ae> | %cn <%ce>%n%B'`.

Write the subject as an instruction, such as "Keep the cursor in place after a reload", in about 70 characters without a full stop. Use the body for the reason and anything surprising.

## 5. Open the pull request

Only when the user asked for one. The base is `master`. Start the title with the roadmap step if there is one: `M3.2.1: Reload unmodified buffers`. In the description, say:

- what changes for the user, and why
- choices a reviewer should look at
- what you tested, and what you did not

Keep it short, and leave out AI attribution and session links here too.
