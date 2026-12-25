//! Commands that need a reply from a language server have to leave the editor usable meanwhile.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use nelix_core::diagnostic::DiagnosticProvider;
use nelix_lsp::lsp;
use nelix_term::application::Application;
use nelix_view::{DocumentId, current_ref, doc, input::parse_macro};
use tempfile::TempDir;

use super::*;

/// Longer than anything takes, but shorter than the time after which a request fails.
const PATIENCE: Duration = Duration::from_secs(15);

/// The failed request and the end of the server are both reported, in any order.
const EXITED: &[&str] = &["closed the stream", "Language server exited"];

/// An editor with a file whose language server holds back its replies.
pub struct SlowServer {
    pub app: Application,
    pub path: PathBuf,
    dir: TempDir,
}

impl SlowServer {
    /// See `fake_language_server.rs` for the kinds of `reply`.
    pub async fn start(text: &str, reply: &str) -> anyhow::Result<Self> {
        Self::with_timeout(text, reply, 20).await
    }

    pub async fn with_timeout(text: &str, reply: &str, timeout: u64) -> anyhow::Result<Self> {
        Self::with_language_server(text, reply, timeout, r#""fake""#).await
    }

    /// `language_server` is the server's entry in `language-servers`.
    async fn with_language_server(
        text: &str,
        reply: &str,
        timeout: u64,
        language_server: &str,
    ) -> anyhow::Result<Self> {
        let dir = tempfile::tempdir()?;
        let root = nelix_stdx::path::canonicalize(dir.path());
        let path = root.join("file.fake");
        std::fs::write(&path, text)?;
        let languages = format!(
            r#"
            [language-server.fake]
            command = '{}'
            args = ['{}', '{reply}']
            timeout = {timeout}

            [[language]]
            name = "text"
            scope = "source.text"
            file-types = ["fake"]
            language-servers = [{language_server}]
            "#,
            env!("CARGO_BIN_EXE_fake-language-server"),
            dir.path().join("release").display(),
        );
        let mut config = test_config();
        config.editor.lsp.enable = true;
        config.editor.auto_completion = false;
        let app = AppBuilder::new()
            .with_config(config)
            .with_lang_loader(test_syntax_loader(Some(languages)))
            .with_file(&path, None)
            .build()?;
        let mut server = Self { app, path, dir };
        server
            .wait_until(|app| {
                let mut servers = app.editor.language_servers.iter_clients();
                servers.any(|server| server.is_initialized())
            })
            .await;
        Ok(server)
    }

    /// Lets the server send what it held back.
    pub fn release(&self) -> anyhow::Result<()> {
        Ok(std::fs::write(self.dir.path().join("release"), "")?)
    }

    pub async fn wait_until(&mut self, condition: impl Fn(&Application) -> bool) {
        let started = Instant::now();
        while !condition(&self.app) {
            assert!(
                started.elapsed() < PATIENCE,
                "text: {:?}, status: {:?}",
                self.text(),
                self.app.editor.get_status()
            );
            self.handle_events("").await.unwrap();
        }
    }

    pub async fn wait_for_text(&mut self, text: &str) {
        self.wait_until(|app| *doc!(app.editor).text() == text)
            .await;
    }

    /// Waits for a message that contains one of `errors`.
    pub async fn wait_for_error(&mut self, errors: &[&str]) {
        self.wait_until(|app| {
            let status = app.editor.get_status();
            status.is_some_and(|(message, _)| errors.iter().any(|error| message.contains(error)))
        })
        .await;
    }

    /// Leaves time for a reply that shouldn't change anything.
    async fn run_for_a_while(&mut self) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(1) {
            self.handle_events("").await.unwrap();
        }
    }

    /// Handles `keys`, which must not take as long as the server does.
    pub async fn press(&mut self, keys: &str) -> anyhow::Result<()> {
        let started = Instant::now();
        self.handle_events(keys).await?;
        assert!(started.elapsed() < PATIENCE, "the editor was blocked");
        Ok(())
    }

    async fn handle_events(&mut self, keys: &str) -> anyhow::Result<()> {
        let keys = parse_macro(keys)?;
        let keys = keys.into_iter().map(|key| Ok(helpers::key(key)));
        let mut keys = futures_util::stream::iter(keys).chain(tokio_stream::pending());
        // Once the editor has been idle, it waits for an event before it is idle again.
        self.app.editor.reset_idle_timer();
        self.app.event_loop_until_idle(&mut keys).await;
        Ok(())
    }

    /// Types `before` and opens the completion menu.
    async fn complete(&mut self, before: &str) -> anyhow::Result<()> {
        self.press(&format!("i{before}<C-x>")).await?;
        self.wait_until(|app| app.editor.last_completion.is_some())
            .await;
        Ok(())
    }

    pub fn text(&self) -> String {
        doc!(self.app.editor).text().to_string()
    }

    fn cursor(&self) -> usize {
        let (view, doc) = current_ref!(self.app.editor);
        doc.selection(view.id)
            .primary()
            .cursor(doc.text().slice(..))
    }

    fn doc_id(&self) -> DocumentId {
        doc!(self.app.editor).id()
    }

    pub async fn close(mut self) -> anyhow::Result<()> {
        test_key_sequence(&mut self.app, Some("<esc>"), None, false).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_after_a_completion_do_not_wait_for_its_import() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "result").await?;
    server.complete("com").await?;
    server.press("<tab><ret>()<left>").await?;
    assert_eq!(server.text(), "complete()\n");

    server.release()?;
    server.wait_for_text("import\ncomplete()\n").await;
    server.press("x<esc>").await?;
    assert_eq!(server.text(), "import\ncomplete(x)\n");

    // Typing in insert mode is one undo step, with the text before the completion as its own.
    server.press("u").await?;
    assert_eq!(server.text(), "com\n");
    server.press("U").await?;
    assert_eq!(server.text(), "import\ncomplete(x)\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_that_accepts_a_completion_is_typed_after_it() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "result").await?;
    server.complete("com").await?;
    server.press("<tab>.a").await?;
    assert_eq!(server.text(), "complete.a\n");
    server.release()?;
    server.wait_for_text("import\ncomplete.a\n").await;
    assert_eq!(server.cursor(), "import\ncomplete.a".len());
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_after_insert_mode_is_its_own_undo_step() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "result").await?;
    server.complete("com").await?;
    server.press("<tab><ret>()<esc>").await?;
    server.release()?;
    server.wait_for_text("import\ncomplete()\n").await;
    server.press("u").await?;
    assert_eq!(server.text(), "complete()\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_undone_completion_gets_no_import() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "result").await?;
    server.complete("com").await?;
    server.press("<tab><ret>()<esc>u").await?;
    assert_eq!(server.text(), "com\n");
    server.release()?;
    server.run_for_a_while().await;
    assert_eq!(server.text(), "com\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completion_repeats_without_waiting_for_its_import() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n\n", "result").await?;
    server.complete("com").await?;
    server.press("<tab><ret>()<esc>j.").await?;
    assert_eq!(server.text(), "complete()\ncomplete()\n");
    server.release()?;
    server
        .wait_for_text("import\ncomplete()\ncomplete()\n")
        .await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_waits_for_the_completion_menu() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "result").await?;
    server.complete("com").await?;
    server.press("<tab><ret> ").await?;
    server.press("com<C-x>").await?;
    server
        .wait_until(|app| app.editor.last_completion.is_some())
        .await;
    server.press("<tab>").await?;
    assert_eq!(server.text(), "complete complete\n");

    server.release()?;
    let doc_id = server.doc_id();
    let version = server.app.editor.document(doc_id).unwrap().version();
    server.run_for_a_while().await;
    let doc = server.app.editor.document(doc_id).unwrap();
    assert_eq!(doc.version(), version, "edited under the open menu");

    server.press("<ret>").await?;
    server
        .wait_for_text("import\nimport\ncomplete complete\n")
        .await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_requested_completion_survives_an_import() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "then-completions").await?;
    server.complete("com").await?;
    server.press("<tab><ret> com<C-x>").await?;
    server.release()?;
    server.wait_for_text("import\ncomplete com\n").await;
    server
        .wait_until(|app| app.editor.last_completion.is_some())
        .await;
    server.press("<tab><ret>").await?;
    server
        .wait_for_text("import\nimport\ncomplete complete\n")
        .await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_is_requested_again_after_a_change() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "outdated-once").await?;
    server.release()?;
    server.complete("com").await?;
    server.press("<tab><ret>()").await?;
    server.wait_for_text("import\ncomplete()\n").await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completion_survives_a_server_error() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "error").await?;
    server.complete("com").await?;
    server.press("<tab><ret>()").await?;
    server.release()?;
    server.wait_for_error(&["no idea"]).await;
    assert_eq!(server.text(), "complete()\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completion_survives_a_server_that_never_replies() -> anyhow::Result<()> {
    let mut server = SlowServer::with_timeout("\n", "result", 2).await?;
    server.complete("com").await?;
    server.press("<tab><ret>()").await?;
    assert_eq!(server.text(), "complete()\n");
    server.wait_for_error(&["timed out"]).await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completion_survives_a_server_that_exits() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "exit").await?;
    server.complete("com").await?;
    server.press("<tab><ret>()").await?;
    server.release()?;
    server.wait_for_error(EXITED).await;
    assert_eq!(server.text(), "complete()\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_a_symbol_does_not_block() -> anyhow::Result<()> {
    let mut server = SlowServer::start("old\n", "result").await?;
    server.press(" r<C-u>new<ret>").await?;
    server.press("l").await?;
    assert_eq!(server.cursor(), 1);
    assert_eq!(server.text(), "old\n");
    server.release()?;
    server.wait_for_text("new old\n").await;
    server.press("u").await?;
    assert_eq!(server.text(), "old\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_is_dropped_when_the_document_changed() -> anyhow::Result<()> {
    let mut server = SlowServer::start("old\n", "result").await?;
    server.press(" r<C-u>new<ret>").await?;
    server.press("ix<esc>").await?;
    server.release()?;
    server.wait_for_error(&["document has changed"]).await;
    assert_eq!(server.text(), "xold\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_is_dropped_when_the_document_was_closed() -> anyhow::Result<()> {
    let mut server = SlowServer::start("old\n", "result").await?;
    let doc_id = server.doc_id();
    server.press(" r<C-u>new<ret>").await?;
    server.press(":new<ret>:buffer-close-others<ret>").await?;
    assert!(server.app.editor.document(doc_id).is_none());
    server.release()?;
    server.wait_for_error(&["document has changed"]).await;
    assert_eq!(server.app.editor.documents().count(), 1);
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_rename_is_reported() -> anyhow::Result<()> {
    for (reply, message) in [("error", &["no idea"][..]), ("exit", EXITED)] {
        let mut server = SlowServer::start("old\n", reply).await?;
        server.press(" r<C-u>new<ret>").await?;
        server.release()?;
        server.wait_for_error(message).await;
        assert_eq!(server.text(), "old\n");
        server.close().await?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_action_does_not_block() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "result").await?;
    server.press(" a").await?;
    server.press("<ret>l").await?;
    assert_eq!(server.cursor(), 1);
    server.release()?;
    server.wait_for_text("action text\n").await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_action_is_dropped_when_the_document_changed() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "result").await?;
    server.press(" a").await?;
    server.press("<ret>ix<esc>").await?;
    server.release()?;
    server.wait_for_error(&["document has changed"]).await;
    assert_eq!(server.text(), "xtext\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_code_action_is_reported() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "error").await?;
    server.press(" a").await?;
    server.press("<ret>").await?;
    server.release()?;
    server.wait_for_error(&["no idea"]).await;
    assert_eq!(server.text(), "text\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn formatting_a_selection_does_not_block() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "result").await?;
    server.press("=l").await?;
    assert_eq!(server.cursor(), 1);
    server.release()?;
    server.wait_for_text("formatted text\n").await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failure_to_format_a_selection_is_reported() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "error").await?;
    server.press("=").await?;
    server.release()?;
    server.wait_for_error(&["no idea"]).await;
    assert_eq!(server.text(), "text\n");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn diagnostic_pickers_leave_out_servers_with_diagnostics_turned_off() -> anyhow::Result<()> {
    let without_diagnostics = r#"{ name = "fake", except-features = ["diagnostics"] }"#;
    for (language_server, cursor) in [(r#""fake""#, 4), (without_diagnostics, 0)] {
        for picker in [" d", " D"] {
            let mut server =
                SlowServer::with_language_server("one\ntwo\n", "result", 20, language_server)
                    .await?;
            let server_id = server
                .app
                .editor
                .language_servers
                .iter_clients()
                .next()
                .unwrap()
                .id();
            let provider = DiagnosticProvider::Lsp {
                server_id,
                identifier: None,
            };
            let start = lsp::Position::new(1, 0);
            let diagnostic = lsp::Diagnostic {
                range: lsp::Range::new(start, start),
                message: "wrong".to_owned(),
                ..Default::default()
            };
            let uri = server.path.clone().into();
            server
                .app
                .editor
                .handle_lsp_diagnostics(&provider, uri, None, vec![diagnostic]);

            // Accepting the diagnostic goes to it. An empty picker has nothing to accept.
            server.press(picker).await?;
            server.press("<ret>").await?;
            assert_eq!(server.cursor(), cursor, "{language_server} {picker}");
            server.close().await?;
        }
    }
    Ok(())
}

/// A folder with two workspace roots in it, each with a file, and an editor whose language server
/// is still starting. The first file is open.
async fn starting_server() -> anyhow::Result<(TempDir, [PathBuf; 2], Application)> {
    // Files outside of the editor's workspace have no root.
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
    let root = nelix_stdx::path::canonicalize(dir.path());
    let files = ["one", "two"].map(|name| root.join(name).join("file.fake"));
    for file in &files {
        std::fs::create_dir(file.parent().unwrap())?;
        std::fs::write(file.with_file_name("fake-root"), "")?;
        std::fs::write(file, "text\n")?;
    }
    let languages = format!(
        r#"
        [language-server.fake]
        command = '{}'
        args = ['{}', 'slow-start']

        [[language]]
        name = "text"
        scope = "source.text"
        file-types = ["fake"]
        roots = ["fake-root"]
        language-servers = ["fake"]
        "#,
        env!("CARGO_BIN_EXE_fake-language-server"),
        root.join("release").display(),
    );
    let mut config = test_config();
    config.editor.lsp.enable = true;
    let app = AppBuilder::new()
        .with_config(config)
        .with_lang_loader(test_syntax_loader(Some(languages)))
        .with_file(&files[0], None)
        .build()?;
    Ok((dir, files, app))
}

/// Runs the editor until the servers were told about `count` files, and a little longer in case
/// there are more. Returns the process, version and URI of each.
async fn opened_files(
    server: &mut SlowServer,
    count: usize,
) -> anyhow::Result<Vec<(String, String, String)>> {
    let log = server.dir.path().join("release.opened");
    let read = move || std::fs::read_to_string(&log).unwrap_or_default();
    server.wait_until(|_| read().lines().count() >= count).await;
    server.run_for_a_while().await;
    let mut opened: Vec<_> = read()
        .lines()
        .map(|line| {
            let mut words = line.split(' ').map(str::to_owned);
            let mut word = || words.next().unwrap();
            (word(), word(), word())
        })
        .collect();
    opened.sort_by(|a, b| a.2.cmp(&b.2));
    Ok(opened)
}

fn uri(path: &std::path::Path) -> String {
    lsp::Url::from_file_path(path).unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_opened_while_its_server_starts_is_opened_once() -> anyhow::Result<()> {
    let (dir, [path, _], app) = starting_server().await?;
    let mut server = SlowServer { app, path, dir };
    let other = server.path.with_file_name("other.fake");
    std::fs::write(&other, "text\n")?;

    // Edits before the server is ready are part of the text that it gets.
    server.press("ix<esc>").await?;
    server.release()?;
    let started = Instant::now();
    let client = {
        let mut clients = server.app.editor.language_servers.iter_clients();
        clients.next().unwrap().clone()
    };
    // The editor doesn't handle events here, so it hasn't noticed yet.
    while !client.is_initialized() {
        assert!(started.elapsed() < PATIENCE);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    server
        .app
        .editor
        .open(&other, nelix_view::editor::Action::Load)?;

    let opened = opened_files(&mut server, 2).await?;
    let uris: Vec<_> = opened.iter().map(|(_, _, uri)| uri.clone()).collect();
    assert_eq!(uris, [uri(&server.path), uri(&other)]);
    assert_eq!(opened[0].1, "1", "the version after the edit");
    server.press("u").await?;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_support_for_several_roots_is_started_for_each() -> anyhow::Result<()> {
    let (dir, [path, other], app) = starting_server().await?;
    let mut server = SlowServer { app, path, dir };
    let action = nelix_view::editor::Action::Load;
    server.app.editor.open(&other, action)?;
    assert_eq!(server.app.editor.language_servers.iter_clients().count(), 1);

    server.release()?;
    let opened = opened_files(&mut server, 2).await?;
    let uris: Vec<_> = opened.iter().map(|(_, _, uri)| uri.clone()).collect();
    assert_eq!(uris, [uri(&server.path), uri(&other)]);
    assert_ne!(opened[0].0, opened[1].0, "each root has its own server");
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn restarting_a_server_replaces_its_diagnostics() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "diagnostics").await?;
    let servers = |app: &Application| -> Vec<_> {
        let diagnostics = app.editor.diagnostics.values().flatten();
        diagnostics
            .map(|(_, provider)| provider.language_server_id())
            .collect()
    };
    server.wait_until(|app| !servers(app).is_empty()).await;
    let before = servers(&server.app);
    assert_eq!(before.len(), 1);

    server.press(":lsp-restart<ret>").await?;
    // The old server exits and the new one starts in any order.
    server
        .wait_until(|app| {
            let now = servers(app);
            now.len() == 1 && now != before
        })
        .await;
    assert_eq!(doc!(server.app.editor).diagnostics().len(), 1);
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completion_replaces_the_prefix_that_it_repeats() -> anyhow::Result<()> {
    let mut server = SlowServer::start("\n", "prefixed").await?;
    server.release()?;
    server.complete("$some-na").await?;
    server.press("<tab><ret>").await?;
    server.wait_for_text("import\n$some-name\n").await;
    server.close().await
}

#[tokio::test(flavor = "multi_thread")]
async fn servers_are_told_what_other_programs_change() -> anyhow::Result<()> {
    let mut server = SlowServer::start("text\n", "watch").await?;
    let folder = server.path.with_file_name("folder");
    std::fs::create_dir(&folder)?;
    let file = folder.join("some.watched");
    let log = server.dir.path().join("release.changed");
    let changes = move || std::fs::read_to_string(&log).unwrap_or_default();

    // The server may only ask for it after the first of these.
    let started = Instant::now();
    while changes().is_empty() {
        assert!(started.elapsed() < PATIENCE);
        std::fs::write(&file, format!("{started:?}{:?}", started.elapsed()))?;
        std::fs::write(folder.join("some.other"), "")?;
        server.run_for_a_while().await;
    }
    assert!(!changes().contains("other"), "{}", changes());

    let count = changes().lines().count();
    std::fs::remove_file(&file)?;
    server
        .wait_until(|_| changes().lines().count() > count)
        .await;
    let deleted = format!("3 {}", uri(&file));
    assert_eq!(changes().lines().last(), Some(deleted.as_str()));

    // What the editor saves is reported once.
    let count = changes().lines().count();
    let open = format!(":o {}<ret>ix<esc>:w<ret>", file.display());
    server.press(&open).await?;
    server
        .wait_until(|_| changes().lines().count() > count)
        .await;
    server.run_for_a_while().await;
    assert_eq!(changes().lines().count(), count + 1, "{}", changes());
    server.close().await
}
