# Vendored crates

Copies of dependencies that need a fix no release or revision has yet. `[patch]` in the
workspace's `Cargo.toml` puts them in place of the originals.

## tree-house-bindings

From [tree-house](https://github.com/helix-editor/tree-house) at
`cdaa1913bda634301068f7050f900f1cccde2f4c`, the revision in `Cargo.toml`, under the MPL-2.0. It
contains the tree-sitter library 0.26.9, under the MIT license. `vendor.sh` and the `readme` key in
`Cargo.toml` are left out.

The change is in `ts_parser__do_all_potential_reductions` in `vendor/src/parser.c`. Without it,
recovering from some syntax errors never ends, mostly in TSX. It comes from tree-sitter 0.27.1.
Remove the copy once tree-house has that version or a newer one. If you change the revision of
tree-house before that, copy the crate again and keep the change.
