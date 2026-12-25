//! Updating a syntax tree must find the same embedded languages as parsing the text again.
//!
//! An update searches only the text around an edit for them, so a mistake there would leave wrong
//! colors and indentation behind until the file is opened again.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use nelix_core::{
    Language, Rope, Syntax, Tendril, Transaction,
    syntax::{Layer, Loader},
    tree_sitter::Node,
};

const TIMEOUT: Duration = Duration::from_secs(20);
const EDITS: usize = 25;

/// Text that starts, ends or breaks up embedded languages.
const INSERTIONS: &[&str] = &[
    "x",
    " ",
    "\n",
    "\"",
    "'",
    "`",
    "(",
    ")",
    "{",
    "}",
    "<",
    ">",
    "/",
    "/*",
    "*/",
    "// a\n",
    "# a\n",
    "<!--",
    "-->",
    "<script>",
    "</script>",
    "<style>",
    "${",
    "```rust\n",
    "```\n",
    "é",
];

/// Repeatable pseudo-random numbers.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }
}

fn random_edit(text: &Rope, random: &mut Random) -> Transaction {
    let mut change = |from: usize, to: usize| {
        let start = from + random.below(to - from + 1);
        let deleted = [0, 0, 0, 1, 5, 60][random.below(6)];
        let insert = INSERTIONS[random.below(INSERTIONS.len())];
        let insert = (deleted == 0 || random.below(2) == 0).then(|| Tendril::from(insert));
        (start, (start + deleted).min(to), insert)
    };
    // Two places at once, like typing with two cursors.
    let middle = text.len_chars() / 2;
    let changes = [change(0, middle), change(middle, text.len_chars())];
    if random.below(2) == 0 {
        Transaction::change(text, changes.into_iter())
    } else {
        Transaction::change(text, changes.into_iter().take(1))
    }
}

/// The tree-sitter nodes, as an incremental parse of broken code may differ from a full one.
fn nodes(node: &Node, out: &mut Vec<(String, std::ops::Range<u32>)>) {
    out.push((node.kind().to_string(), node.byte_range()));
    for child in node.children() {
        nodes(&child, out);
    }
}

/// The languages at a byte from the outermost to the innermost, with their trees.
fn layers(syntax: &Syntax, byte: u32) -> Vec<Layer> {
    syntax.layers_for_byte_range(byte, byte).collect()
}

/// Compares the languages at every byte. Below a tree that tree-sitter itself parsed
/// differently, the languages may differ too.
fn assert_same_languages(updated: &Syntax, parsed: &Syntax, text: &Rope, context: &str) {
    let mut compared = std::collections::HashMap::new();
    for byte in 0..text.len_bytes() as u32 {
        let (left, right) = (layers(updated, byte), layers(parsed, byte));
        for depth in 0..left.len().max(right.len()) {
            let language = |syntax: &Syntax, layers: &[Layer]| {
                layers.get(depth).map(|layer| syntax.layer(*layer).language)
            };
            assert_eq!(
                language(updated, &left),
                language(parsed, &right),
                "{context}: languages differ at byte {byte}, depth {depth}"
            );
            let same_tree = *compared
                .entry((left[depth], right[depth]))
                .or_insert_with(|| {
                    let [mut a, mut b] = [Vec::new(), Vec::new()];
                    if let Some(tree) = updated.layer(left[depth]).tree() {
                        nodes(&tree.root_node(), &mut a);
                    }
                    if let Some(tree) = parsed.layer(right[depth]).tree() {
                        nodes(&tree.root_node(), &mut b);
                    }
                    a == b
                });
            if !same_tree {
                break;
            }
        }
    }
}

fn check(path: &Path, language: Language, loader: &Loader) {
    let source = std::fs::read_to_string(path).unwrap();
    // Enough to hold every kind of embedded language, and short enough to parse again each time.
    let mut text = Rope::from(source.lines().take(150).collect::<Vec<_>>().join("\n"));
    let mut syntax = Syntax::with_timeout(text.slice(..), language, TIMEOUT, loader).unwrap();
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for step in 0..EDITS {
        let old_text = text.clone();
        let edit = random_edit(&old_text, &mut random);
        assert!(edit.apply(&mut text));
        syntax
            .update(
                old_text.slice(..),
                text.slice(..),
                edit.changes(),
                TIMEOUT,
                loader,
            )
            .unwrap();
        let parsed = Syntax::with_timeout(text.slice(..), language, TIMEOUT, loader).unwrap();
        let context = format!("{} after edit {step} ({edit:?})", path.display());
        assert_same_languages(&syntax, &parsed, &text, &context);
    }
}

#[test]
fn updates_find_the_same_embedded_languages_as_a_full_parse() {
    let loader = nelix_core::config::default_lang_loader();
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/indent");
    for file in [
        "html.html",
        "javascript.js",
        "nix.nix",
        "php.php",
        "rust.rs",
        "svelte.svelte",
        "vue.vue",
    ] {
        let path = samples.join(file);
        let language = loader.language_for_filename(&path).unwrap();
        check(&path, language, &loader);
    }
}
