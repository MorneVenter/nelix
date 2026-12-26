//! Fixes for mistakes in grammars that upstream hasn't corrected yet.
//!
//! A grammar's scanner is C code that runs inside the editor, so a wrong memory access in one
//! ends the whole editor, with the unsaved work in it. The patches are part of the program, so
//! that `nlx --grammar fetch` applies them too.

/// The patch for `grammar` at `revision`. A user who picks another revision gets it unchanged.
pub(super) fn find(grammar: &str, revision: &str) -> Option<&'static str> {
    PATCHES
        .iter()
        .find(|patch| patch.grammar == grammar && patch.revision == revision)
        .map(|patch| patch.diff)
}

struct Patch {
    grammar: &'static str,
    /// The revision in `languages.toml` that the patch was written for.
    revision: &'static str,
    diff: &'static str,
}

macro_rules! patches {
    ($($grammar:literal @ $revision:literal,)*) => {
        &[$(Patch {
            grammar: $grammar,
            revision: $revision,
            diff: include_str!(concat!("../../grammar-patches/", $grammar, ".patch")),
        }),*]
    };
}

const PATCHES: &[Patch] = patches! {
    "agda" @ "e8d47a6987effe34d5595baf321d82d3519a8527",
    "beancount" @ "97e38a1f9a20ec3d34ea9381bb45f2ba988c0de0",
    "crystal" @ "df4a68b4e9844c855ba49e2ba2caac63abfd95ad",
    "gren" @ "cecd8ce9b18f1803d37682f33b6224978fd04d31",
    "ink" @ "a58dd59c5266aa4c834ad0b441ec2b822055da0e",
    "koka" @ "07b1ce29a06656b552f7f198e572499062ccfffe",
    "koto" @ "e8d41cbaca867aa1b0213e1fc1caeaf593da7bf7",
    "luau" @ "71b03e66b2c8dd04e0133c9b998a54a58f239ca4",
    "mojo" @ "aae8c9cd4f5875ffbd3804fd4bf7dc7bcff55eaa",
    "nickel" @ "993603d47173b0b6098f92a4d6a89505f719fec2",
    "python" @ "26855eabccb19c6abf499fbc5b8dc7cc9ab8bc64",
    "snakemake" @ "68010430c3e51c0e84c1ce21c6551df0e2469f51",
    "swift" @ "82bb3a533e0801fd2bbaa11dc49676e10bf41948",
    "tlaplus" @ "add40814fda369f6efd989977b2c498aaddde984",
    "typst" @ "46cf4ded12ee974a70bf8457263b67ad7ee0379d",
    "vento" @ "4569bc1fb81f050ca4ef3ceefdd31cfeb35c4f0a",
    "wesl" @ "b600a65818e4dd7f4d32407d1427643c27f3c389",
    "yaml" @ "0e36bed171768908f331ff7dff9d956bae016efb",
};

#[cfg(test)]
mod test {
    use super::PATCHES;
    use crate::grammar::{Configuration, GrammarSource};

    /// Updating a grammar would otherwise drop its patch without anyone noticing.
    #[test]
    fn patches_fit_the_revisions_in_languages_toml() {
        let config: Configuration = crate::config::default_lang_config().try_into().unwrap();
        for patch in PATCHES {
            let grammar = config
                .grammar
                .iter()
                .find(|grammar| grammar.grammar_id == patch.grammar)
                .unwrap_or_else(|| panic!("no grammar named {}", patch.grammar));
            let GrammarSource::Git { revision, .. } = &grammar.source else {
                panic!("{} has no revision", patch.grammar);
            };
            assert_eq!(
                revision, patch.revision,
                "check whether {} still needs its patch",
                patch.grammar
            );
        }
    }
}
