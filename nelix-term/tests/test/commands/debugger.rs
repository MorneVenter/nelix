use std::{future::Future, pin::pin, time::Duration};

use futures_util::StreamExt;
use nelix_core::diagnostic::Severity;
use nelix_view::{current_ref, doc, input::parse_macro};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

use super::*;

/// The adapter's side of a debug session. The test decides when it replies.
struct Adapter(BufReader<TcpStream>);

impl Adapter {
    /// Receives the next message, which must be a request for `command`.
    async fn expect(&mut self, command: &str) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            self.0.read_line(&mut line).await.unwrap();
            match line.trim().strip_prefix("Content-Length: ") {
                Some(value) => length = value.parse().unwrap(),
                None => break,
            }
        }
        let mut content = vec![0; length];
        self.0.read_exact(&mut content).await.unwrap();
        let request: Value = serde_json::from_slice(&content).unwrap();
        assert_eq!(request["command"], command, "{request}");
        request
    }

    async fn send(&mut self, message: Value) {
        let message = message.to_string();
        let message = format!("Content-Length: {}\r\n\r\n{message}", message.len());
        self.0.write_all(message.as_bytes()).await.unwrap();
    }

    async fn reply(&mut self, request: &Value, body: Value) {
        self.send(json!({
            "type": "response",
            "request_seq": request["seq"],
            "success": true,
            "command": request["command"],
            "body": body,
        }))
        .await;
    }

    async fn event(&mut self, event: &str, body: Value) {
        self.send(json!({ "type": "event", "event": event, "body": body }))
            .await;
    }

    async fn stop(&mut self, reason: &str) {
        self.event("stopped", json!({ "reason": reason, "threadId": 1 }))
            .await;
    }
}

struct Session {
    app: Application,
    file: tempfile::NamedTempFile,
    listener: TcpListener,
}

impl Session {
    async fn new() -> anyhow::Result<Self> {
        let languages = r#"
            [[language]]
            name = "debugged"
            scope = "source.debugged"
            file-types = ["debugged"]

            [language.debugger]
            name = "fake"
            transport = "tcp"
            command = "unused"
            templates = [{ name = "run", request = "launch", args = {} }]
        "#;
        let mut file = tempfile::Builder::new().suffix(".debugged").tempfile()?;
        std::io::Write::write_all(&mut file, b"one\ntwo\nthree\nfour\n")?;
        let app = AppBuilder::new()
            .with_lang_loader(helpers::test_syntax_loader(Some(languages.into())))
            .with_file(file.path(), None)
            .build()?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        Ok(Self {
            app,
            file,
            listener,
        })
    }

    /// Lets the editor run while `future` does.
    async fn during<T>(&mut self, future: impl Future<Output = T>) -> T {
        let mut future = pin!(future);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        loop {
            let mut input = tokio_stream::pending();
            tokio::select! {
                result = &mut future => return result,
                _ = self.app.event_loop_until_idle(&mut input) => {}
                _ = tokio::time::sleep_until(deadline) => panic!("nothing happened"),
            }
        }
    }

    /// Lets the editor run until `condition` holds.
    async fn until(&mut self, condition: impl Fn(&Application) -> bool) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        while !condition(&self.app) {
            assert!(tokio::time::Instant::now() < deadline, "never happened");
            let mut input = tokio_stream::pending();
            self.app.event_loop_until_idle(&mut input).await;
        }
    }

    /// The debug menu, `<space>G`, stays open until Escape.
    async fn type_keys(&mut self, keys: &str) -> anyhow::Result<()> {
        let keys = parse_macro(keys)?.into_iter();
        let keys = keys.map(|key| Ok(helpers::key(key)));
        let mut keys = futures_util::stream::iter(keys).chain(tokio_stream::pending());
        self.app.event_loop_until_idle(&mut keys).await;
        Ok(())
    }

    /// Starts a session with an adapter that has not replied to anything yet.
    async fn connect(&mut self) -> anyhow::Result<Adapter> {
        let address = self.listener.local_addr()?;
        self.type_keys(&format!(":debug-remote {address} run<ret>"))
            .await?;
        assert_eq!(self.status(), "Starting debugger...");
        // The system accepts connections by itself, so this doesn't need the editor to run.
        let (stream, _) = self.listener.accept().await?;
        Ok(Adapter(BufReader::new(stream)))
    }

    /// Starts a session and stops the thread on line `line`.
    async fn stopped_at(&mut self, line: usize) -> anyhow::Result<Adapter> {
        let mut adapter = self.connect().await?;
        let initialize = self.during(adapter.expect("initialize")).await;
        adapter.reply(&initialize, json!({})).await;
        let launch = self.during(adapter.expect("launch")).await;
        adapter.reply(&launch, Value::Null).await;
        adapter.event("initialized", Value::Null).await;
        adapter.stop("entry").await;
        let trace = self.during(adapter.expect("stackTrace")).await;
        adapter.reply(&trace, self.frames(line)).await;
        self.until(|app| cursor_line(app) == line).await;
        Ok(adapter)
    }

    /// The stack of a thread that stopped on line `line`.
    fn frames(&self, line: usize) -> Value {
        json!({ "stackFrames": [{
            "id": 7,
            "name": "main",
            "source": { "path": self.file.path() },
            "line": line,
            "column": 1,
        }] })
    }

    fn status(&self) -> String {
        let status = self.app.editor.get_status();
        status.map_or_else(String::new, |(message, _)| message.to_string())
    }
}

/// The line of the cursor, counted from 1.
fn cursor_line(app: &Application) -> usize {
    let (view, doc) = current_ref!(app.editor);
    let text = doc.text().slice(..);
    doc.selection(view.id).primary().cursor_line(text) + 1
}

fn current_thread_is_stopped(app: &Application) -> bool {
    let debugger = app.editor.debug_adapters.get_active_client();
    debugger.is_some_and(|debugger| debugger.current_stack_frame().is_some())
}

#[tokio::test(flavor = "multi_thread")]
async fn editor_stays_usable_while_the_debugger_is_silent() -> anyhow::Result<()> {
    let mut session = Session::new().await?;
    session.type_keys("<space>Gb<esc>").await?;
    let mut adapter = session.connect().await?;

    let initialize = session.during(adapter.expect("initialize")).await;
    session.type_keys("i1<esc>").await?;
    session.type_keys(":debug-start<ret>").await?;
    assert!(session.status().contains("already starting"));
    let capabilities = json!({ "supportsConfigurationDoneRequest": true });
    adapter.reply(&initialize, capabilities).await;

    let launch = session.during(adapter.expect("launch")).await;
    adapter.event("initialized", Value::Null).await;
    let breakpoints = session.during(adapter.expect("setBreakpoints")).await;
    assert_eq!(
        breakpoints["arguments"]["breakpoints"],
        json!([{ "line": 1 }])
    );
    session.type_keys("i2<esc>").await?;
    let verified = json!({ "breakpoints": [{ "id": 1, "verified": true, "line": 3 }] });
    adapter.reply(&breakpoints, verified).await;

    let done = session.during(adapter.expect("configurationDone")).await;
    session.type_keys("i3<esc>").await?;
    adapter.reply(&done, Value::Null).await;
    adapter.reply(&launch, Value::Null).await;
    session
        .until(|app| app.editor.breakpoints.values().any(|b| b[0].line == 2))
        .await;

    adapter.stop("breakpoint").await;
    let trace = session.during(adapter.expect("stackTrace")).await;
    session.type_keys("i4<esc>").await?;
    adapter.reply(&trace, session.frames(3)).await;
    session.until(|app| cursor_line(app) == 3).await;

    assert_eq!(doc!(session.app.editor).text().line(0), "1234one\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn reply_about_changed_breakpoints_is_ignored() -> anyhow::Result<()> {
    let mut session = Session::new().await?;
    let mut adapter = session.stopped_at(2).await?;

    session.type_keys("<space>Gb<esc>").await?;
    let first = session.during(adapter.expect("setBreakpoints")).await;
    session.type_keys("j<space>Gb<esc>").await?;
    let second = session.during(adapter.expect("setBreakpoints")).await;
    let moved = json!({ "breakpoints": [{ "id": 1, "verified": true, "line": 4 }] });
    adapter.reply(&first, moved).await;
    // An adapter doesn't have to repeat the line.
    let kept = json!({ "breakpoints": [{ "verified": true }, { "verified": true }] });
    adapter.reply(&second, kept).await;

    session
        .until(|app| app.editor.breakpoints.values().any(|b| b[0].verified))
        .await;
    let breakpoints = session.app.editor.breakpoints.values().next().unwrap();
    let lines: Vec<_> = breakpoints.iter().map(|b| b.line).collect();
    assert_eq!(lines, [1, 2]);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn replies_about_an_earlier_stop_are_ignored() -> anyhow::Result<()> {
    let mut session = Session::new().await?;
    let mut adapter = session.stopped_at(2).await?;

    session.type_keys(":debug-eval x<ret>").await?;
    let evaluate = session.during(adapter.expect("evaluate")).await;
    session.type_keys("<space>Gv<esc>").await?;
    let scopes = session.during(adapter.expect("scopes")).await;
    adapter.event("continued", json!({ "threadId": 1 })).await;
    adapter
        .reply(
            &evaluate,
            json!({ "result": "old", "variablesReference": 0 }),
        )
        .await;
    adapter.reply(&scopes, json!({ "scopes": [] })).await;

    adapter.stop("step").await;
    let old_trace = session.during(adapter.expect("stackTrace")).await;
    assert_ne!(session.status(), "old");
    adapter.event("continued", json!({ "threadId": 1 })).await;
    adapter.reply(&old_trace, session.frames(4)).await;
    adapter.stop("step").await;
    let trace = session.during(adapter.expect("stackTrace")).await;
    assert_eq!(cursor_line(&session.app), 2);
    adapter.reply(&trace, session.frames(3)).await;
    session.until(|app| cursor_line(app) == 3).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn step_that_stops_before_its_reply_arrives_is_shown() -> anyhow::Result<()> {
    let mut session = Session::new().await?;
    let mut adapter = session.stopped_at(2).await?;

    session.type_keys("<space>Gn<esc>").await?;
    let next = session.during(adapter.expect("next")).await;
    adapter.stop("step").await;
    let trace = session.during(adapter.expect("stackTrace")).await;
    adapter.reply(&next, Value::Null).await;
    adapter.reply(&trace, session.frames(3)).await;
    session.until(|app| cursor_line(app) == 3).await;
    session.type_keys("l").await?;
    assert!(current_thread_is_stopped(&session.app));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn session_ends_once_the_adapter_confirms() -> anyhow::Result<()> {
    let mut session = Session::new().await?;
    let mut adapter = session.stopped_at(2).await?;

    adapter.event("terminated", Value::Null).await;
    let disconnect = session.during(adapter.expect("disconnect")).await;
    session.type_keys("ix<esc>").await?;
    adapter.reply(&disconnect, Value::Null).await;
    session
        .until(|app| app.editor.debug_adapters.get_active_client().is_none())
        .await;
    assert!(session.status().starts_with("Terminated debugging session"));
    assert_eq!(doc!(session.app.editor).text().line(1), "xtwo\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn starting_the_debugger_can_fail_or_be_cancelled() -> anyhow::Result<()> {
    let mut session = Session::new().await?;
    let mut adapter = session.connect().await?;
    let initialize = session.during(adapter.expect("initialize")).await;
    session.type_keys("<space>Gt<esc>").await?;
    assert!(!session.app.editor.debug_adapters.is_starting());
    adapter.reply(&initialize, json!({})).await;
    // The editor hangs up instead of launching anything.
    let mut rest = Vec::new();
    session
        .during(adapter.0.read_to_end(&mut rest))
        .await
        .unwrap_or_default();
    assert!(rest.is_empty());

    drop(adapter);
    let mut adapter = session.connect().await?;
    session.during(adapter.expect("initialize")).await;
    drop(adapter);
    session
        .until(|app| !app.editor.debug_adapters.is_starting())
        .await;
    let (message, severity) = session.app.editor.get_status().unwrap();
    assert!(message.starts_with("Failed to start debug client"));
    assert_eq!(severity, &Severity::Error);
    Ok(())
}
