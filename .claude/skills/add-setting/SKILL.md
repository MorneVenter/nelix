---
name: add-setting
description: Add, change or remove a Nelix editor setting in the `Config` struct, with its default, validation, live reload and documentation. Use when a change needs a config option, or when asked to make something configurable.
---

# Add a setting

## 1. Decide whether it should exist

Nelix prefers a good default to an option. Add a setting only if you can name two groups of people who need different values and can't be served by one behavior. If you can't, improve the default and tell the user why there is no setting.

## 2. Add it

In `nelix-view/src/editor/config.rs`:

1. Add a field to `Config`. Group related fields in their own struct.
2. Set the default in `impl Default for Config`, never in the code that reads the setting, so that `:get` and the book show it.
3. A nested struct needs `#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]` and its own `Default`, so users can set one field without the others.
4. Use an enum for a fixed set of values, and reject impossible values while deserializing, with a message that says what is allowed.

Then describe it in `SETTINGS` in `nelix-view/src/editor/settings.rs`: its name, its category in the settings menu, the values it takes and its help text. The settings menu, the book, `:set`, `:toggle`, `:get` and their completion use this. `cargo test -p nelix-view settings` fails if the description is missing or doesn't match what `Config` accepts, and `cargo test -p nelix-term settings` fails if the menu has no control that can hold its default.

Name it after what the user sees, not how it works. Avoid negative names such as `disable-x`.

A setting that differs by language belongs in `LanguageConfiguration` in `nelix-core/src/syntax/config.rs` instead.

## 3. Read it live

Read `editor.config()` or `doc.config.load()` at the point of use. Settings change through `:set` and `:config-reload`, so don't copy one at startup. If state must be built or cleared when it changes, use a `ConfigDidChange` hook, as `handlers/document_highlight.rs` does.

`editor.config()` returns a guard. Copy out what you need instead of holding it while config may change.

## 4. Finish

1. Run `cargo xtask docgen`, which writes the tables that `book/src/editor.md` includes. Add prose and an example there if the help text isn't enough. A new section needs a heading and an `{{#include ./generated/settings.md:<section>}}` line.
2. Test the default behavior and the changed behavior, building the config with `helpers::test_config()`.
3. Check `:set <name> <value>` and the settings menu (`Space ,`) in the running editor.
4. Add it to `CHANGELOG.md`.

Renaming or removing a setting breaks existing configs, because unknown keys are errors. List it under "Breaking changes".
