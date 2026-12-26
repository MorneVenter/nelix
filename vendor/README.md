# Vendored crates

Copies of dependencies that need a fix no release or revision has yet. `[patch]` in the
workspace's `Cargo.toml` puts them in place of the originals.

## tree-house-bindings

From [tree-house](https://github.com/helix-editor/tree-house) at
`cdaa1913bda634301068f7050f900f1cccde2f4c`, the revision in `Cargo.toml`, under the MPL-2.0. It
contains the tree-sitter library 0.26.9, under the MIT license. `vendor.sh` and the `readme` key in
`Cargo.toml` are left out.
