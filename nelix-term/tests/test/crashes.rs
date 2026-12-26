//! Input that once crashed the editor or lost data.

#[cfg(unix)]
use std::time::Duration;

use super::*;

use nelix_core::diagnostic::Severity;
use nelix_view::{doc, document::Mode};

/// A config with one more mapping, written like in the config file.
fn config_with_key(mode: Mode, mapping: &str) -> anyhow::Result<Config> {
    let mut config = test_config();
    config.keys.insert(mode, toml::from_str(mapping)?);
    Ok(config)
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_after_closing_the_last_window() -> anyhow::Result<()> {
    let config = config_with_key(Mode::Insert, r#"C-q = ["wclose", "normal_mode"]"#)?;
    test_key_sequence(
        &mut AppBuilder::new().with_config(config).build()?,
        Some("i<C-q>"),
        None,
        true,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn macro_goes_on_after_closing_the_last_window() -> anyhow::Result<()> {
    let config = config_with_key(Mode::Normal, r#"X = "@:q!<ret>jj:ix""#)?;
    test_key_sequence(
        &mut AppBuilder::new().with_config(config).build()?,
        Some("X"),
        None,
        true,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn windows_without_room_for_text() -> anyhow::Result<()> {
    let text = "#[你|]#👨‍👩‍👧\tпривет\n你好你好\n\n";
    for (split, count) in [("<C-w>s", 90), ("<C-w>v", 70)] {
        let mut app = AppBuilder::new().with_input_text(text).build()?;
        test_key_sequences(
            &mut app,
            vec![
                (Some(split.repeat(count).as_str()), None),
                (Some("lllljzjzk"), None),
                (Some("<C-w>o"), None),
            ],
            false,
        )
        .await?;
    }
    Ok(())
}

/// The end of the line, where the message is drawn, is scrolled out of view.
#[tokio::test(flavor = "multi_thread")]
async fn diagnostic_left_of_the_view() -> anyhow::Result<()> {
    let text = format!("short\n{}\n", "long ".repeat(80));
    let mut app = AppBuilder::new()
        .with_input_text(format!("#[s|]#{}", &text[1..]))
        .build()?;
    let doc = nelix_view::doc_mut!(app.editor);
    let provider = nelix_core::diagnostic::DiagnosticProvider::Lsp {
        server_id: Default::default(),
        identifier: None,
    };
    doc.replace_diagnostics(
        [nelix_core::Diagnostic {
            range: nelix_core::diagnostic::Range { start: 0, end: 5 },
            ends_at_word: true,
            starts_at_word: true,
            zero_width: false,
            line: 0,
            message: "a message".to_string(),
            severity: Some(Severity::Hint),
            code: None,
            provider,
            tags: Vec::new(),
            source: None,
            data: None,
        }],
        &[],
        None,
    );
    test_key_sequences(
        &mut app,
        vec![(Some("jgl"), None), (Some("k"), None)],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn update_command_saves() -> anyhow::Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    test_key_sequence(
        &mut AppBuilder::new().with_file(file.path(), None).build()?,
        Some("ihello<esc>:update<ret>"),
        Some(&|app| assert!(!app.editor.is_err())),
        false,
    )
    .await?;
    assert_file_has_content(&mut file, &LineFeedHandling::Native.apply("hello"))
}

#[tokio::test(flavor = "multi_thread")]
async fn buffer_is_gone_before_its_write_ends() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (first, second) = (dir.path().join("first"), dir.path().join("second"));
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        Some(&format!(
            ":w --no-format --no-code-actions {}<ret>:o {}<ret>:wqa!<ret>",
            first.display(),
            second.display()
        )),
        None,
        true,
    )
    .await?;
    assert!(first.exists());
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_write_does_not_drop_the_others_on_exit() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = AppBuilder::new().with_input_text("#[n|]#ew").build()?;
    let new_doc = doc!(app.editor).id();
    app.editor
        .save(new_doc, Some(dir.path().join("missing/dir")), false)?;
    let mut files = Vec::new();
    for i in 0..20 {
        let file = dir.path().join(i.to_string());
        let doc = app.editor.new_file(nelix_view::editor::Action::Load);
        app.editor.save(doc, Some(file.clone()), false)?;
        files.push(file);
    }
    assert_eq!(app.close().await.len(), 1, "the failed write is reported");
    for file in &files {
        assert!(file.exists(), "{file:?}");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn reload_waits_for_the_write() -> anyhow::Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    test_key_sequence(
        &mut AppBuilder::new().with_file(file.path(), None).build()?,
        Some("ihello<esc>:w<ret>:reload<ret>"),
        Some(&|app| assert!(doc!(app.editor).text().to_string().starts_with("hello"))),
        false,
    )
    .await?;
    assert_file_has_content(&mut file, &LineFeedHandling::Native.apply("hello"))
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn hanging_formatter_does_not_stop_the_write() -> anyhow::Result<()> {
    let mut file = tempfile::Builder::new().suffix(".rs").tempfile()?;
    let loader = test_syntax_loader(Some(
        r#"
            [[language]]
            name = "rust"
            auto-format = true
            formatter = { command = "sleep", args = ["100"] }
        "#
        .to_string(),
    ));
    let mut app = AppBuilder::new()
        .with_file(file.path(), None)
        .with_lang_loader(loader)
        .build()?;
    tokio::time::timeout(
        Duration::from_secs(50),
        test_key_sequence(&mut app, Some("ihello<esc>:wq<ret>"), None, true),
    )
    .await??;
    assert_file_has_content(&mut file, &LineFeedHandling::Native.apply("hello"))
}

/// The shell would print what the terminal sent while the editor was closing.
#[tokio::test(flavor = "multi_thread")]
async fn input_during_exit_is_dropped() -> anyhow::Result<()> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    for event in nelix_view::input::parse_macro(":q!<ret>jjj")? {
        tx.send(Ok(key(event)))?;
    }
    let mut input = tokio_stream::wrappers::UnboundedReceiverStream::new(rx);
    AppBuilder::new().build()?.run(&mut input).await?;
    assert!(input.into_inner().is_empty());
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn long_prompt_history_with_wide_characters() -> anyhow::Result<()> {
    let keys = format!(
        ":{}<ret>:{}<ret>:<C-p><C-p><C-n><C-w><C-u><esc>",
        "é你".repeat(80),
        "a".repeat(151)
    );
    test_key_sequence(&mut AppBuilder::new().build()?, Some(&keys), None, false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn write_finishes_before_the_next_command_of_a_mapping() -> anyhow::Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    let mapping = format!(
        "X = [':write', ':insert-output cat {}']",
        file.path().display()
    );
    let config = config_with_key(Mode::Normal, &mapping)?;
    test_key_sequence(
        &mut AppBuilder::new()
            .with_config(config)
            .with_file(file.path(), None)
            .build()?,
        Some("ihello<esc>X"),
        Some(&|app| {
            let text = doc!(app.editor).text().to_string();
            assert_eq!(text.matches("hello").count(), 2);
        }),
        false,
    )
    .await?;
    assert_file_has_content(&mut file, &LineFeedHandling::Native.apply("hello"))
}

#[tokio::test(flavor = "multi_thread")]
async fn editorconfig_section_with_wide_characters() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    std::fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n[資料[0-9].txt]\nindent_style = space\nindent_size = 7\n",
    )?;
    let file = dir.path().join("資料1.txt");
    std::fs::write(&file, "text\n")?;
    test_key_sequence(
        &mut AppBuilder::new().with_file(file, None).build()?,
        None,
        Some(&|app| {
            let indent_style = doc!(app.editor).indent_style;
            assert_eq!(indent_style, nelix_core::indent::IndentStyle::Spaces(7));
        }),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn incrementing_a_number_with_repeated_separators() -> anyhow::Result<()> {
    test(("#[0___1|]#\n", "<C-a>", "#[0___2|]#\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn rainbow_brackets_without_colors() -> anyhow::Result<()> {
    let mut config = test_config();
    config.editor.rainbow_brackets = true;
    let mut file = tempfile::Builder::new().suffix(".rs").tempfile()?;
    std::io::Write::write_all(&mut file, b"fn main() { (1, [2]); }\n")?;
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_file(file.path(), None)
        .build()?;
    let theme = "rainbow = []\n\"ui.selection\" = { bg = \"blue\" }";
    app.editor.set_theme(toml::from_str(theme)?)?;
    // It is drawn after each step.
    test_key_sequences(&mut app, vec![(Some("l"), None), (Some("h"), None)], false).await
}
