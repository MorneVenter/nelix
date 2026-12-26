---
paths:
  - "languages.toml"
  - "runtime/**"
  - "tests/indent/**"
  - "tests/query/**"
  - "theme.toml"
  - "base16_theme.toml"
---

# Languages, queries and themes

- In queries, the last matching pattern wins and the innermost node wins. Put general patterns first and specific ones after.
- Use only capture names Nelix knows: `book/src/theme-scopes.md` for highlights, `book/src/guides` for the rest. Queries copied from other editors use different names and need translating.
- Share queries between related languages with `; inherits: <language>` on the first line instead of copying.
- Many languages may inherit from the file you edit. Find them with `grep -rn "inherits:.*<language>" runtime/queries` and check those too.
- Add a fixture for every query fix, in `tests/query/highlights/<language>` or `tests/indent/<language>.<ext>`.
- `[[grammar]]` entries need `source.git` and a fixed `rev`. Never commit a local `source.path` or anything in `runtime/grammars`.
- Fixes for a crash in a grammar go in `nelix-loader/grammar-patches`, listed in `nelix-loader/src/grammar/patches.rs`. When you change the revision of such a grammar, check whether upstream has the fix. If not, make the patch fit the new revision.
- When a grammar stays behind its newest revision, say why in a comment in `languages.toml`.
- Third-party themes keep their author, source and license comments. Read `runtime/themes/third-party/README.md` before adding one.
