#[cfg(feature = "integration")]
mod test {
    mod helpers;

    use nelix_core::{Selection, syntax::config::AutoPairConfig};
    use nelix_term::config::Config;

    use indoc::indoc;

    use self::helpers::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn hello_world() -> anyhow::Result<()> {
        test(("#[\n|]#", "ihello world<esc>", "hello world#[|\n]#")).await?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn steps_without_keys_end() -> anyhow::Result<()> {
        let mut app = AppBuilder::new().build()?;
        // Events left over from starting the editor can end the first few.
        test_key_sequences(&mut app, vec![(None, None); 5], false).await
    }

    mod auto_pairs;
    mod command_line;
    mod commands;
    mod comparing;
    mod completion;
    mod crashes;
    mod external_changes;
    mod file_tree;
    mod folding;
    mod git;
    mod language_server;
    mod mappings;
    mod movement;
    mod moving_lines;
    mod recent_files;
    mod scrolling;
    mod searching;
    mod settings;
    mod splits;
}
