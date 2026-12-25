use std::time::{Duration, Instant};

use nelix_core::{Transaction, diagnostic::Severity};
use nelix_view::doc;
use tokio::sync::mpsc::UnboundedSender;
use tokio_stream::wrappers::UnboundedReceiverStream;

use super::*;

/// The keys for a shell command that runs `then` after the editor has shown that it is waiting.
fn slowly(then: &str) -> String {
    if cfg!(windows) {
        format!("ping -n 2 127.0.0.1 <gt>nul && {then}")
    } else {
        format!("sleep 0.4 && {then}")
    }
}

/// The keys for a shell command that runs for longer than any test.
const ENDLESS: &str = if cfg!(windows) {
    "ping -n 60 127.0.0.1 <gt>nul"
} else {
    "sleep 60"
};

/// A config that binds Ctrl-g to `commands`, which come from [`slowly`] or need no escaping.
fn config_with_key(mode: &str, commands: &str) -> anyhow::Result<Config> {
    let commands = commands.replace("<gt>", ">");
    let mut config = test_config();
    let keys = toml::from_str(&format!("[{mode}]\nC-g = {commands}"))?;
    nelix_term::keymap::merge_keys(&mut config.keys, keys);
    Ok(config)
}

/// An editor whose keys are sent one part at a time, without waiting for it to be idle.
pub(super) struct Session {
    pub app: Application,
    keys: UnboundedSender<std::io::Result<helpers::TerminalEvent>>,
    input: UnboundedReceiverStream<std::io::Result<helpers::TerminalEvent>>,
}

impl Session {
    pub fn new(app: Application) -> Self {
        let (keys, input) = tokio::sync::mpsc::unbounded_channel();
        Self {
            app,
            keys,
            input: UnboundedReceiverStream::new(input),
        }
    }

    pub fn type_keys(&self, keys: &str) -> anyhow::Result<()> {
        for key in nelix_view::input::parse_macro(keys)? {
            self.keys.send(Ok(helpers::key(key)))?;
        }
        Ok(())
    }

    /// Lets the editor run. Returns whether it became idle, which it never does while it waits for
    /// a program.
    pub async fn run_for(&mut self, time: Duration) -> bool {
        let idle = self.app.event_loop_until_idle(&mut self.input);
        tokio::time::timeout(time, idle).await.is_ok()
    }

    /// Lets the editor run until it has finished everything.
    pub async fn run(&mut self) {
        assert!(self.run_for(Duration::from_secs(30)).await, "still busy");
    }

    /// Presses `key` until the editor is no longer waiting for a program. It has no effect until
    /// the editor has shown that it waits.
    pub async fn stop_with(&mut self, key: &str) -> anyhow::Result<()> {
        let started = Instant::now();
        while !self.run_for(Duration::from_millis(400)).await {
            assert!(started.elapsed() < Duration::from_secs(30), "still running");
            self.type_keys(key)?;
        }
        Ok(())
    }

    pub fn text(&self) -> String {
        doc!(self.app.editor).text().to_string()
    }

    pub fn status(&self) -> String {
        let status = self.app.editor.get_status();
        status.map_or_else(String::new, |(message, _)| message.to_string())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_typed_while_a_pipe_runs_act_on_its_output() -> anyhow::Result<()> {
    // Escape is typed before the user can know that the program is slow, so it isn't meant for it.
    let keys = format!("|{}<ret><esc>d", slowly("echo new text"));
    test(("#[one|]# two\n", keys, "#[ |]#two\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn macro_with_slow_pipe_is_recorded_and_replayed_in_order() -> anyhow::Result<()> {
    let keys = format!("Q|{}<ret>iX<esc>Qqr!", slowly("echo a"));
    test(("#[one|]#\n", keys, "XX#[|!]#\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn repeated_insert_waits_for_slow_command() -> anyhow::Result<()> {
    for command in ["echo b", &slowly("echo b")] {
        let config = config_with_key("insert", &format!("':append-output {command}'"))?;
        test_with_config(
            AppBuilder::new().with_config(config),
            ("#[|x]#\n", "ia<C-g>c<esc>2.gg", "#[a|]#xcabcabcb\n"),
        )
        .await?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_bound_to_one_key_wait_for_slow_pipe() -> anyhow::Result<()> {
    let commands = format!(
        "[':pipe {}', 'delete_selection', 'insert_mode']",
        slowly("echo new")
    );
    let config = config_with_key("normal", &commands)?;
    test_with_config(
        AppBuilder::new().with_config(config),
        ("#[one|]# two\n", "<C-g>x<esc>", "x#[| ]#two\n"),
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn escape_and_ctrl_c_stop_a_pipe() -> anyhow::Result<()> {
    for stop in ["<esc>", "<C-c>"] {
        let app = AppBuilder::new()
            .with_input_text("#[one|]# two\n")
            .build()?;
        let mut session = Session::new(app);
        session.type_keys(&format!("|{ENDLESS}<ret>"))?;
        assert!(!session.run_for(Duration::from_millis(100)).await);
        session.type_keys("d")?;
        session.stop_with(stop).await?;
        assert_eq!(session.text(), "one two\n", "including the held `d`");
        assert!(session.status().starts_with("Stopped: "));

        session.type_keys("d")?;
        session.run().await;
        assert_eq!(session.text(), " two\n");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_a_macro_drops_the_rest_of_it() -> anyhow::Result<()> {
    let mut app = AppBuilder::new().with_input_text("#[one|]#\n").build()?;
    let keys = format!("|{ENDLESS}<ret>d");
    app.editor.registers.write('@', vec![keys])?;
    let mut session = Session::new(app);
    session.type_keys("q")?;
    session.stop_with("<esc>").await?;
    assert_eq!(session.text(), "one\n");
    assert!(session.app.editor.macro_replaying.is_empty());
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn output_is_discarded_if_the_buffer_changed_meanwhile() -> anyhow::Result<()> {
    let app = AppBuilder::new().with_input_text("#[one|]#\n").build()?;
    let mut session = Session::new(app);
    session.type_keys(&format!("|{}<ret>", slowly("echo new")))?;
    assert!(!session.run_for(Duration::from_millis(100)).await);

    let (view, doc) = nelix_view::current!(session.app.editor);
    let change = Transaction::change(doc.text(), [(0, 0, Some("changed ".into()))].into_iter());
    doc.apply(&change, view.id);
    session.run().await;

    assert_eq!(session.text(), "changed one\n");
    assert!(session.status().starts_with("The buffer changed meanwhile"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn output_is_discarded_if_the_buffer_was_closed_meanwhile() -> anyhow::Result<()> {
    let app = AppBuilder::new().with_input_text("#[one|]#\n").build()?;
    let mut session = Session::new(app);
    session.type_keys(&format!("|{}<ret>", slowly("echo new")))?;
    assert!(!session.run_for(Duration::from_millis(100)).await);

    let id = doc!(session.app.editor).id();
    assert!(session.app.editor.close_document(id, true).is_ok());
    session.run().await;

    assert_ne!(session.text(), "new\n");
    assert!(session.status().starts_with("The buffer changed meanwhile"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn failing_pipe_leaves_the_text_and_lets_later_keys_run() -> anyhow::Result<()> {
    let mut session = Session::new(AppBuilder::new().with_input_text("#[one|]#\n").build()?);
    session.type_keys("|exit 3<ret>")?;
    session.run().await;
    assert_eq!(session.text(), "one\n");
    let (message, severity) = session.app.editor.get_status().unwrap();
    assert_eq!(message, "Shell command failed: status 3");
    assert_eq!(severity, &Severity::Error);

    session.type_keys("|exit 3<ret>d")?;
    session.run().await;
    assert_eq!(session.text(), "\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn pipe_handles_large_and_unread_input() -> anyhow::Result<()> {
    let text: String = (0..200_000).map(|i| format!("{i:06}\n")).collect();
    let app = AppBuilder::new()
        .with_input_text(format!("#[{text}|]#"))
        .build()?;
    let mut session = Session::new(app);

    session.type_keys("|sort<ret>")?;
    session.run().await;
    assert_eq!(session.text().replace("\r\n", "\n"), text);

    // `echo` doesn't read its input, which is far larger than a pipe holds.
    session.type_keys("|echo done<ret>")?;
    session.run().await;
    assert_eq!(session.text().trim_end(), "done");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn keep_pipe_keeps_selections_that_the_command_accepts() -> anyhow::Result<()> {
    let find = if cfg!(windows) { "findstr" } else { "grep" };
    test((
        "#(one|)# #[two|]# #(ton|)#\n",
        format!("${find} o<ret>"),
        "#(one|)# #[two|]# #(ton|)#\n",
    ))
    .await?;
    test((
        "#(one|)# #[two|]# #(ton|)#\n",
        format!("${find} n<ret>"),
        "#(one|)# two #[ton|]#\n",
    ))
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_shell_expansions_run_one_after_another() -> anyhow::Result<()> {
    let mut session = Session::new(AppBuilder::new().build()?);
    let slow = slowly("echo a");
    session.type_keys(&format!(":echo %sh{{{slow}}} %sh{{echo b}}<ret>"))?;
    assert!(!session.run_for(Duration::from_millis(100)).await);
    session.run().await;
    assert_eq!(session.status(), "a b");

    session.type_keys(&format!(":echo %sh{{{ENDLESS}}}<ret>"))?;
    session.stop_with("<esc>").await?;
    assert!(session.status().starts_with("Stopped: "));
    Ok(())
}
