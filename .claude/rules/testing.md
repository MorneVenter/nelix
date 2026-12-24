---
paths:
  - "**/*.rs"
  - "tests/**"
---

# Testing

- Put logic in a unit test beside the code, in `#[cfg(test)] mod test`. Any change to editor behavior also needs an integration test in `nelix-term/tests/test`.
- Test the edges that break editors: empty document, start and end of file, no final newline, several selections, a backwards selection, a count, multi-byte and wide characters, CRLF.
- Name a test after the behavior it checks. Test one behavior in each.

Most integration tests are input, keys, expected output:

```rust
#[tokio::test(flavor = "multi_thread")]
async fn delete_word_with_two_cursors() -> anyhow::Result<()> {
    test((
        "#[o|]#ne two\n#(t|)#hree four\n",
        "wd",
        "#[t|]#wo\n#(f|)#our\n",
    ))
    .await
}
```

- The default line feed handling turns `\n` into the platform's line ending, so the same test runs on Windows. Pass `LineFeedHandling::AsIs` as a fourth element only to test line endings themselves.
- For config, files or several steps, use `AppBuilder` with `test_with_config`, or `test_key_sequences` with a closure that inspects `app.editor`. See `splits.rs`.
- Add a new test file as a `mod` in `nelix-term/tests/integration.rs`, or it never runs.
- `test_config()` turns off language servers and word completion. Tests must not need the network, a language server or the user's config.
- Don't use `sleep` to wait for the editor. `test_key_sequences` runs the event loop until idle after each step. To wait for background work, add a step without keys.
- Pass `should_exit` as `true` only if the keys quit the editor. Otherwise the helpers quit it, whatever is open or unsaved.
- Test waiting for a language server with `SlowServer` in `tests/test/language_server.rs`. It runs `fake_language_server.rs`, which holds back its replies until the test releases them.
- A failing test is yours until shown otherwise; compare with `master`.
