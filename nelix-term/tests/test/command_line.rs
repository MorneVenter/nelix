use super::*;

use nelix_core::diagnostic::Severity;
use nelix_term::application::Application;

#[tokio::test(flavor = "multi_thread")]
async fn history_completion() -> anyhow::Result<()> {
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        Some(":asdf<ret>:theme d<C-n><tab>"),
        Some(&|app| {
            assert!(!app.editor.is_err());
        }),
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn prompt_reset_anchor() -> anyhow::Result<()> {
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        Some(":string wider than the terminal window causing the anchor location to be non zero which would panic when the line is deleted<C-u>"),
        Some(&|app| {
            assert!(!app.editor.is_err());
        }),
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn keymap_typable_uses_register() -> anyhow::Result<()> {
    let mut config = Config::default();
    config.keys.insert(
        nelix_view::document::Mode::Normal,
        toml::from_str(r#"X = ":yank-join ,""#)?,
    );
    test_key_sequence(
        &mut AppBuilder::new()
            .with_config(config)
            .with_input_text("#[one|]#\n#(two|)#\n")
            .build()?,
        Some("\"aX"),
        Some(&|app| {
            assert!(!app.editor.is_err());
            assert_eq!(
                Some("one,two".into()),
                app.editor.registers.first('a', &app.editor)
            );
        }),
        false,
    )
    .await?;

    Ok(())
}

async fn test_statusline(
    line: &str,
    expected_status: &str,
    expected_severity: Severity,
) -> anyhow::Result<()> {
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        Some(&format!("{line}<ret>")),
        Some(&|app| {
            let (status, &severity) = app.editor.get_status().unwrap();
            assert_eq!(
                severity, expected_severity,
                "'{line}' printed {severity:?}: {status}"
            );
            assert_eq!(status.as_ref(), expected_status);
        }),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn variable_expansion() -> anyhow::Result<()> {
    test_statusline(r#":echo %{cursor_line}"#, "1", Severity::Info).await?;
    // Double quotes can be used with expansions:
    test_statusline(
        r#":echo "line%{cursor_line}line""#,
        "line1line",
        Severity::Info,
    )
    .await?;
    // Within double quotes you can escape the percent token for an expansion by doubling it.
    test_statusline(
        r#":echo "%%{cursor_line}""#,
        "%{cursor_line}",
        Severity::Info,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn unicode_expansion() -> anyhow::Result<()> {
    test_statusline(r#":echo %u{20}"#, " ", Severity::Info).await?;
    test_statusline(r#":echo %u{0020}"#, " ", Severity::Info).await?;
    test_statusline(r#":echo %u{25CF}"#, "●", Severity::Info).await?;
    // Not a valid Unicode codepoint:
    test_statusline(
        r#":echo %u{deadbeef}"#,
        "'echo': could not interpret 'deadbeef' as a Unicode character code",
        Severity::Error,
    )
    .await?;

    Ok(())
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn shell_expansion() -> anyhow::Result<()> {
    test_statusline(
        r#":echo %sh{echo "hello world"}"#,
        "hello world",
        Severity::Info,
    )
    .await?;

    // Shell expansion is recursive.
    test_statusline(":echo %sh{echo '%{cursor_line}'}", "1", Severity::Info).await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn register_expansion() -> anyhow::Result<()> {
    test_statusline(
        r#":set-register a hello world<ret>:echo %reg{a}"#,
        "hello world",
        Severity::Info,
    )
    .await?;
    test_statusline(r#":echo %reg{a}"#, "", Severity::Info).await?;
    test_statusline(
        r#":echo %reg{abc}"#,
        "'echo': Invalid register `abc`: should only be a single character",
        Severity::Error,
    )
    .await?;

    // Register expansion evaluation is *not* recursive.
    test_statusline(
        r#":set-register a b<ret>:set-register b hello<ret>:echo %reg{%reg{a}}"#,
        "'echo': Invalid register `%reg{a}`: should only be a single character",
        Severity::Error,
    )
    .await?;
    test_statusline(
        r#":set-register a hello<ret>:set-register b %%reg{a}<ret>:echo %reg{b}"#,
        "%reg{a}",
        Severity::Info,
    )
    .await?;

    // However, you can copy the contents of one register into another with this expansion if you
    // want to.
    test_statusline(
        r#":set-register a hello<ret>:set-register b %reg{a}<ret>:echo %reg{b}"#,
        "hello",
        Severity::Info,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn percent_escaping() -> anyhow::Result<()> {
    test_statusline(
        r#":sh echo hello 10%"#,
        "'run-shell-command': '%' was not properly escaped. Please use '%%'",
        Severity::Error,
    )
    .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn completing_a_command_keeps_its_arguments() -> anyhow::Result<()> {
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        Some(":ech hello<A-b><left><tab><ret>"),
        Some(&|app| assert_eq!(app.editor.get_status().unwrap().0, "hello")),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn completing_an_argument_keeps_the_ones_after_it() -> anyhow::Result<()> {
    test_key_sequence(
        &mut AppBuilder::new().build()?,
        // The second completion replaces the first, and not what comes after it.
        Some(":echo %{cursor_l} end<A-b><left><left><tab><tab><S-tab><ret>"),
        Some(&|app| assert_eq!(app.editor.get_status().unwrap().0, "1 end")),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn files_in_folders_with_spaces_are_completed() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = nelix_stdx::path::canonicalize(dir.path());
    for folder in ["one two", "it's three"] {
        std::fs::create_dir(root.join(folder))?;
        std::fs::write(root.join(folder).join("file.txt"), "")?;
    }
    let open = |keys: &str| format!(":open {}{keys}<ret>", root.join("").display());
    let mut cases = vec![
        (open("o<tab><tab>"), "one two"),
        (open("o<tab>f<tab>"), "one two"),
        (open("it<tab><tab>"), "it's three"),
    ];
    if cfg!(unix) {
        cases.push((open("one\\ two/f<tab>"), "one two"));
    }
    for (keys, folder) in cases {
        test_key_sequence(
            &mut AppBuilder::new().build()?,
            Some(&keys),
            Some(&|app| {
                let file = root.join(folder).join("file.txt");
                assert_eq!(
                    nelix_view::doc!(app.editor).path(),
                    Some(file.as_path()),
                    "{keys}"
                );
            }),
            false,
        )
        .await?;
    }
    Ok(())
}

fn screen(app: &Application) -> String {
    let screen = app.screen();
    let area = *screen.area();
    let line = |row| -> String {
        let cells = (0..area.width).filter_map(|column| screen.get(column, row));
        cells.map(|cell| cell.symbol.as_str()).collect()
    };
    let lines: Vec<_> = (0..area.height).map(line).collect();
    lines.join("\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_are_typed_in_a_floating_window() -> anyhow::Result<()> {
    let mut app = AppBuilder::new().build()?;
    let check = |app: &Application| {
        let screen = screen(app);
        assert!(screen.contains("╭─ Command ─"), "{screen}");
        assert!(screen.contains("│ : write"), "{screen}");
        assert!(screen.contains("write-quit-all"), "{screen}");
        assert!(screen.contains("Write changes to disk"), "{screen}");
    };
    let is_gone = |app: &Application| assert!(!screen(app).contains("Command"));
    test_key_sequences(
        &mut app,
        vec![
            (Some(":write"), Some(&check)),
            (Some("<esc>"), Some(&is_gone)),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_leaves_the_match_visible() -> anyhow::Result<()> {
    let lines: String = (0..200).map(|line| format!("line {line}\n")).collect();
    let mut app = AppBuilder::new()
        .with_input_text(format!("#[|]#{lines}"))
        .build()?;
    let check = |app: &Application| {
        let screen = screen(app);
        assert!(screen.contains("╭─ Search ─"), "{screen}");
        assert!(screen.contains("line 199 "), "{screen}");
    };
    test_key_sequences(&mut app, vec![(Some("/199"), Some(&check))], false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_can_be_at_the_bottom() -> anyhow::Result<()> {
    let mut config = helpers::test_config();
    config.editor.command_line = nelix_view::editor::CommandLineStyle::Bottom;
    let mut app = AppBuilder::new().with_config(config).build()?;
    let check = |app: &Application| {
        let screen = screen(app);
        assert!(screen.lines().last().unwrap().starts_with(":write"));
        assert!(!screen.contains("Command"), "{screen}");
    };
    test_key_sequences(&mut app, vec![(Some(":write"), Some(&check))], false).await
}
