//! Mappings with several commands, sequences in insert mode, and the command palette.

use super::*;

use nelix_view::{doc, document::Mode};

fn app_with_key(mode: Mode, mapping: &str, text: &str) -> anyhow::Result<AppBuilder> {
    let mut config = test_config();
    config.keys.insert(mode, toml::from_str(mapping)?);
    Ok(AppBuilder::new().with_config(config).with_input_text(text))
}

#[tokio::test(flavor = "multi_thread")]
async fn every_set_command_of_a_mapping_takes_effect() -> anyhow::Result<()> {
    let mapping = "X = [':set scrolloff 1', ':toggle search.wrap-around', ':set text-width 33']";
    test_key_sequence(
        &mut app_with_key(Mode::Normal, mapping, "#[a|]#\n")?.build()?,
        Some("X"),
        Some(&|app| {
            let config = app.editor.config();
            assert_eq!(config.scrolloff, 1);
            assert!(!config.search.wrap_around);
            assert_eq!(config.text_width, 33);
        }),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn key_that_breaks_off_an_insert_sequence_is_handled() -> anyhow::Result<()> {
    for (keys, expected) in [
        ("ijkd", "#[\n|]#"),
        ("ijjkd", "j#[\n|]#"),
        ("ija<esc>", "ja#[|b]#\n"),
        ("ij<ret><esc>", "j\n#[|b]#\n"),
        ("ij<esc>", "j#[|b]#\n"),
    ] {
        let app = app_with_key(Mode::Insert, r#"j = { k = "normal_mode" }"#, "#[b|]#\n")?;
        test_with_config(app, ("#[b|]#\n", keys, expected)).await?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn palette_command_waits_for_a_key() -> anyhow::Result<()> {
    test(("#[a|]#bc\n", "<space>?find_next_char<ret>c", "#[abc|]#\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn palette_command_opens_a_prompt() -> anyhow::Result<()> {
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        Some("<space>?command_mode<ret>set scrolloff 1<ret>"),
        Some(&|app| assert_eq!(app.editor.config().scrolloff, 1)),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn goto_file_ignores_trailing_punctuation() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let target = dir.path().join("target.txt");
    std::fs::write(&target, "")?;
    std::fs::write(dir.path().join("exact;"), "")?;
    for (name, expected) in [("target.txt;", "target.txt"), ("exact;", "exact;")] {
        let file = dir.path().join("start");
        std::fs::write(&file, format!("{name}\n"))?;
        test_key_sequence(
            &mut AppBuilder::new().with_file(&file, None).build()?,
            Some("gf"),
            Some(&|app| {
                let path = doc!(app.editor).path().unwrap();
                assert_eq!(path.file_name().unwrap(), expected);
            }),
            false,
        )
        .await?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn function_at_the_end_without_a_newline() -> anyhow::Result<()> {
    for (keys, expected) in [
        ("lmaf", "\n#[fn b() {\n  2\n}|]#"),
        ("h]f", "\n#[fn b() {\n  2\n}|]#"),
    ] {
        test_with_config(
            AppBuilder::new().with_file("function.rs", None),
            (
                "\n#[f|]#n b() {\n  2\n}",
                keys,
                expected,
                LineFeedHandling::AsIs,
            ),
        )
        .await?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn delete_pair_with_the_cursor_on_the_closing_bracket() -> anyhow::Result<()> {
    test_with_config(
        AppBuilder::new().with_file("pair.rs", None),
        (
            "use foo::{bar, baz#[}|]#;\n",
            "mdm",
            "use foo::bar, baz#[;|]#\n",
        ),
    )
    .await
}
