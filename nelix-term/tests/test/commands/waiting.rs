//! Waiting for writes, the clipboard and the arguments of formatters without blocking the editor.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use super::{shell::Session, *};

/// Long enough for the editor to show that it waits.
const A_WHILE: Duration = Duration::from_millis(500);

/// An editor with a file that is formatted when it is saved.
fn with_formatter(file: &Path, formatter: &str) -> anyhow::Result<Session> {
    let languages = format!(
        r#"
        [[language]]
        name = "rust"
        auto-format = true
        formatter = {formatter}
        "#
    );
    let app = AppBuilder::new()
        .with_file(file, None)
        .with_lang_loader(test_syntax_loader(Some(languages)))
        .build()?;
    Ok(Session::new(app))
}

/// An editor whose clipboard is a file, which `yank` reads and `paste` writes.
fn with_clipboard(text: &str, yank: &str, paste: &str) -> anyhow::Result<Session> {
    let mut config = test_config();
    config.editor.clipboard_provider = toml::from_str::<toml::Table>(&format!(
        r#"
        [provider.custom]
        yank = {{ command = "sh", args = ["-c", '{yank}'] }}
        paste = {{ command = "sh", args = ["-c", '{paste}'] }}
        "#
    ))?["provider"]
        .clone()
        .try_into()?;
    let app = AppBuilder::new()
        .with_config(config)
        .with_input_text(text)
        .build()?;
    Ok(Session::new(app))
}

fn rust_file() -> std::io::Result<tempfile::NamedTempFile> {
    tempfile::Builder::new().suffix(".rs").tempfile()
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_can_be_stopped_while_a_file_is_formatted() -> anyhow::Result<()> {
    for command in [":wq", ":x", ":w<ret>:bc", ":wqa"] {
        let file = rust_file()?;
        let mut session = with_formatter(file.path(), r#"{ command = "sleep", args = ["60"] }"#)?;
        // What is typed after the command is meant for what comes after the wait.
        session.type_keys(&format!("ihello<esc>{command}<ret>itoo late<esc>"))?;
        assert!(!session.run_for(A_WHILE).await, "{command} did not wait");
        assert!(session.app.editor.write_count == 0);

        session.stop_with("<esc>").await?;
        assert!(!session.app.editor.should_close(), "{command}");
        assert_eq!(session.text().trim_end(), "hello", "{command}");
        assert!(session.status().contains("Stopped waiting"), "{command}");

        // The editor can be used, and the file is still saved.
        session.type_keys("iX<esc>")?;
        session.run().await;
        assert!(session.text().contains('X'), "{command}");
        let started = Instant::now();
        while file.as_file().metadata()?.len() == 0 {
            assert!(started.elapsed() < Duration::from_secs(20), "not saved");
            session.type_keys("<esc>")?;
            session.run_for(A_WHILE).await;
        }
        let saved = std::fs::read_to_string(file.path())?;
        assert_eq!(saved, session.text(), "{command}");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_typed_while_a_buffer_closes_go_to_the_next_one() -> anyhow::Result<()> {
    let mut file = rust_file()?;
    let formatter = r#"{ command = "sh", args = ["-c", "sleep 0.4; echo formatted"] }"#;
    let mut session = with_formatter(file.path(), formatter)?;
    session.type_keys("ihello<esc>:w<ret>:bc<ret>inext<esc>")?;
    session.run().await;
    assert_eq!(session.text().trim_end(), "next");
    assert_file_has_content(&mut file, "formatted\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_save_keeps_the_editor_open_and_names_the_command() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("missing").join("file.rs");
    let formatter = r#"{ command = "sh", args = ["-c", "sleep 0.4; echo formatted"] }"#;
    let mut session = with_formatter(&file, formatter)?;
    session.type_keys("ihello<esc>:wq<ret>")?;
    session.run().await;
    assert!(!session.app.editor.should_close());
    let status = session.status();
    assert!(status.contains("'write-quit': can't save file"), "{status}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn shell_expansions_for_a_formatter_do_not_block() -> anyhow::Result<()> {
    let mut file = rust_file()?;
    let formatter = r#"{ command = "sh", args = ["-c", "echo %sh{sleep 2; echo %{language}}"] }"#;
    let mut session = with_formatter(file.path(), formatter)?;
    let started = Instant::now();
    session.type_keys("ihello<esc>:w<ret>")?;
    session.run_for(Duration::from_millis(200)).await;
    assert!(started.elapsed() < Duration::from_millis(1500), "blocked");

    // Quitting waits for the save.
    session.type_keys(":q<ret>")?;
    session.run().await;
    assert!(session.app.editor.should_close(), "{}", session.status());
    assert_file_has_content(&mut file, "rust\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paste_waits_for_the_yank_before_it() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let clipboard = dir.path().join("clipboard");
    let clipboard = clipboard.display();
    let yank = format!("sleep 0.3; cat {clipboard}");
    let paste = format!("sleep 0.3; cat > {clipboard}");
    let mut session = with_clipboard("#[a|]#b", &yank, &paste)?;
    // The paste selects its text, which `d` deletes.
    session.type_keys("<space>y<space>pd<space>p")?;
    session.run().await;
    assert_eq!(session.text().trim_end(), "aba");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn pastes_what_another_program_copied_after_a_yank() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let clipboard = dir.path().join("clipboard");
    let yank = format!("cat {}", clipboard.display());
    let paste = format!("cat > {}", clipboard.display());
    let mut session = with_clipboard("#[foo|]#", &yank, &paste)?;
    session.type_keys("<space>y")?;
    session.run().await;
    session.app.editor.registers.finish_clipboard_writes().await;
    assert_eq!(std::fs::read_to_string(&clipboard)?, "foo");

    std::fs::write(&clipboard, "foobar")?;
    session.type_keys("<space>R")?;
    session.run().await;
    assert_eq!(session.text().trim_end(), "foobar");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hanging_clipboard_can_be_stopped() -> anyhow::Result<()> {
    let mut session = with_clipboard("#[a|]#b", "sleep 60", "sleep 60")?;
    for keys in [
        "<space>p",
        "<space>R",
        ":clipboard-paste-after<ret>",
        "i<C-r>+",
    ] {
        let started = Instant::now();
        session.type_keys(keys)?;
        assert!(!session.run_for(A_WHILE).await, "{keys} did not wait");
        session.stop_with("<esc>").await?;
        assert!(started.elapsed() < Duration::from_secs(10), "blocked");
        assert_eq!(session.text().trim_end(), "ab", "{keys}");
        session.type_keys("<esc>")?;
        session.run().await;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn yanking_to_a_failing_clipboard_shows_an_error() -> anyhow::Result<()> {
    let mut session = with_clipboard("#[a|]#b", "exit 1", "cat >/dev/null; sleep 0.2; exit 1")?;
    session.type_keys("<space>y")?;
    let started = Instant::now();
    while !session.status().contains("clipboard provider") {
        assert!(started.elapsed() < Duration::from_secs(20), "no error");
        session.type_keys("<esc>")?;
        session.run().await;
    }
    // What was yanked can still be pasted.
    session.type_keys("<space>p")?;
    session.run().await;
    assert_eq!(session.text().trim_end(), "aab");
    Ok(())
}
