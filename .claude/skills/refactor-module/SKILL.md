---
name: refactor-module
description: Split a large file or restructure Nelix code into focused modules without changing behavior. Use when asked to refactor, modularize, extract or clean up code, or for roadmap stage 1.5.
---

# Refactor a module

The result must behave exactly as before. If you find a bug on the way, note it and fix it in a separate commit.

## 1. Prepare

1. List the callers of what you will move: `grep -rn "<name>" --include='*.rs' .`
2. Run the tests that cover it. If the behavior isn't covered, add tests first, in their own commit.
3. Choose the split by topic: things that change together stay together. Aim for a module you can describe in one sentence without "and". Don't split by kind, such as `types.rs` and `functions.rs`, or purely by line count.

## 2. Move, then improve

Use a separate commit for each step, so that reviewers can check moves with `git diff --color-moved`.

1. **Move** code unchanged to `<parent>/<topic>.rs`, adjusting only imports and visibility.
2. **Narrow** visibility to what the callers need.
3. **Separate** logic from state: extract pure functions, move them down to `nelix-core` if they depend only on text and selections, and unit test them.
4. **Remove** duplicates and dead code that the move exposed.

Compile after each step. Update callers to the new path rather than leaving re-exports behind.

For `commands.rs`: move the functions to `commands/<topic>.rs` as `pub(super)`, import them in `commands.rs`, and leave their entries in `static_commands!`, which needs the names in scope. `commands/motion.rs` and the modules beside it already work this way. Renaming a command breaks users' key bindings, so don't.

## 3. Check

- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo integration-test` pass, with no edits to existing tests beyond import paths.
- `cargo xtask docgen` leaves no diff: command names and descriptions are unchanged.
- No crate gained a dependency on a higher layer.
- Each new module has a short `//!` comment saying what it is for.
- `docs/architecture.md` is still correct.
