use std::time::{Duration, Instant};

use futures_util::StreamExt;
use nelix_view::{doc, input::parse_macro};

use super::*;

/// Moving a file asks language servers for edits first. The editor has to stay usable meanwhile.
#[tokio::test(flavor = "multi_thread")]
async fn moving_a_file_does_not_wait_for_a_language_server() -> anyhow::Result<()> {
    let python = if cfg!(windows) { "python" } else { "python3" };
    if nelix_stdx::env::which(python).is_err() {
        eprintln!("skipped, because {python} is not installed");
        return Ok(());
    }
    let server = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/test/slow_language_server.py"
    );
    let languages = format!(
        r#"
        [language-server.slow]
        command = '{python}'
        args = ['{server}']

        [[language]]
        name = "text"
        scope = "source.text"
        file-types = ["slow"]
        language-servers = ["slow"]
        "#
    );
    let dir = tempfile::tempdir()?;
    let dir = nelix_stdx::path::canonicalize(dir.path());
    let (from, to) = (dir.join("from.slow"), dir.join("to.slow"));
    std::fs::write(&from, "")?;

    let mut config = helpers::test_config();
    config.editor.lsp.enable = true;
    let mut app = helpers::AppBuilder::new()
        .with_config(config)
        .with_lang_loader(helpers::test_syntax_loader(Some(languages)))
        .with_file(&from, None)
        .build()?;

    let initialized = |app: &Application| {
        let mut servers = app.editor.language_servers.iter_clients();
        servers.any(|server| server.is_initialized())
    };
    let started = Instant::now();
    while !initialized(&app) {
        assert!(started.elapsed() < Duration::from_secs(30), "no server");
        app.event_loop_until_idle(&mut tokio_stream::pending())
            .await;
    }

    let keys = format!(":move {}<ret>ityped<esc>", to.display());
    let keys = parse_macro(&keys)?;
    let keys = keys.into_iter().map(|key| Ok(helpers::key(key)));
    let mut keys = futures_util::stream::iter(keys).chain(tokio_stream::pending());
    app.event_loop_until_idle(&mut keys).await;
    assert_eq!(doc!(app.editor).text().line(0), "typed");
    assert!(from.exists(), "the server hasn't replied yet");

    let started = Instant::now();
    while from.exists() {
        assert!(started.elapsed() < Duration::from_secs(30), "no reply");
        app.event_loop_until_idle(&mut tokio_stream::pending())
            .await;
    }
    test_key_sequence(&mut app, Some(":wq<ret>"), None, true).await?;
    assert_eq!(std::fs::read_to_string(to)?.trim_end(), "from server typed");
    Ok(())
}
