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

    mod auto_pairs;
    mod command_line;
    mod commands;
    mod completion;
    mod movement;
    mod scrolling;
    mod splits;
}
