//! Staging, conflicts and blame, with real repositories.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use nelix_term::application::Application;
use nelix_view::doc;
use tempfile::TempDir;

use super::*;

const PATIENCE: Duration = Duration::from_secs(20);

pub(super) struct Repo {
    pub(super) app: Application,
    pub(super) root: PathBuf,
    _dir: TempDir,
}

/// Makes a repository in which `file.txt` is committed with this text.
pub(super) fn repository(text: &str) -> anyhow::Result<(PathBuf, TempDir)> {
    let dir = tempfile::tempdir()?;
    let root = nelix_stdx::path::canonicalize(dir.path());
    helpers::git(&root, &["init", "--quiet"]);
    // Also for the commands that don't go through the helper, such as those of the editor.
    for (name, value) in [
        ("user.name", "test"),
        ("user.email", "test@example.com"),
        ("core.autocrlf", "false"),
    ] {
        helpers::git(&root, &["config", name, value]);
    }
    fs::write(root.join("file.txt"), text)?;
    helpers::git(&root, &["add", "."]);
    helpers::git(&root, &["commit", "--quiet", "-m", "First commit"]);
    Ok((root, dir))
}

fn output(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git").current_dir(root).args(args).output();
    String::from_utf8(output.unwrap().stdout).unwrap()
}

impl Repo {
    pub(super) async fn open(committed: &str) -> anyhow::Result<Self> {
        let (root, dir) = repository(committed)?;
        Self::open_in(root, dir, "file.txt")
    }

    pub(super) fn open_in(root: PathBuf, dir: TempDir, file: &str) -> anyhow::Result<Self> {
        Self::open_with(helpers::test_config(), root, dir, file)
    }

    pub(super) fn open_with(
        config: Config,
        root: PathBuf,
        dir: TempDir,
        file: &str,
    ) -> anyhow::Result<Self> {
        let app = AppBuilder::new()
            .with_config(config)
            .with_file(root.join(file), None)
            .build()?;
        Ok(Self {
            app,
            root,
            _dir: dir,
        })
    }

    pub(super) async fn press(&mut self, keys: &str) -> anyhow::Result<()> {
        for key in nelix_view::input::parse_macro(keys)? {
            self.app.handle_terminal_events(Ok(helpers::key(key))).await;
        }
        Ok(())
    }

    pub(super) async fn wait_for(&mut self, condition: impl Fn(&Self) -> bool) {
        let started = Instant::now();
        while !condition(self) {
            assert!(
                started.elapsed() < PATIENCE,
                "message: {:?}, screen:\n{}",
                self.app.editor.get_status(),
                self.screen()
            );
            run_event_loop_until_idle(&mut self.app).await;
        }
    }

    pub(super) async fn wait_for_message(&mut self, message: &str) {
        self.wait_for(|it| {
            let status = it.app.editor.get_status();
            status.is_some_and(|(text, _)| text.contains(message))
        })
        .await;
    }

    pub(super) fn screen(&self) -> String {
        let screen = self.app.screen();
        let area = *screen.area();
        let lines = (0..area.height).map(|row| {
            let cells = (0..area.width).map(|column| screen.get(column, row).unwrap());
            let line: String = cells.map(|cell| cell.symbol.as_str()).collect();
            line.trim_end().to_owned()
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    pub(super) fn text(&self) -> String {
        doc!(self.app.editor).text().to_string()
    }

    fn staged(&self) -> String {
        output(&self.root, &["show", ":file.txt"])
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_change_is_staged_without_saving() -> anyhow::Result<()> {
    let mut repo = Repo::open("a\nb\nc\nd\ne\n").await?;
    repo.press("rAgerE").await?;
    assert_eq!(repo.text(), "A\nb\nc\nd\nE\n");
    repo.press("<space>gs").await?;
    repo.wait_for_message("Staged 1 change").await;
    assert_eq!(repo.staged(), "a\nb\nc\nd\nE\n");
    assert_eq!(
        fs::read_to_string(repo.root.join("file.txt"))?,
        "a\nb\nc\nd\ne\n"
    );
    assert!(doc!(repo.app.editor).is_modified());
    // Both are marked, but the staged one looks different.
    repo.wait_for(|it| it.screen().contains("▏E") && it.screen().contains("▍A"))
        .await;

    repo.press("<space>gs").await?;
    repo.wait_for_message("There is no change here").await;
    repo.press("<space>gr").await?;
    repo.wait_for_message("Unstaged 1 change").await;
    assert_eq!(repo.staged(), "a\nb\nc\nd\ne\n");
    repo.wait_for(|it| it.screen().contains("▍E")).await;

    repo.press("<space>gS").await?;
    repo.wait_for_message("Staged '").await;
    assert_eq!(repo.staged(), "A\nb\nc\nd\nE\n");
    repo.press("<space>gR").await?;
    repo.wait_for_message("Unstaged '").await;
    assert_eq!(repo.staged(), "a\nb\nc\nd\ne\n");

    repo.press("<space>gu").await?;
    assert_eq!(repo.text(), "A\nb\nc\nd\ne\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn new_and_deleted_files_are_staged() -> anyhow::Result<()> {
    let (root, dir) = repository("a\n")?;
    fs::write(root.join("new.txt"), "one\n")?;
    let mut repo = Repo::open_in(root, dir, "new.txt")?;
    repo.press("<space>gS").await?;
    repo.wait_for_message("new.txt'").await;
    let status = ["status", "--porcelain"];
    assert_eq!(output(&repo.root, &status), "A  new.txt\n");
    repo.wait_for(|it| it.screen().contains("▏one")).await;

    fs::remove_file(repo.root.join("file.txt"))?;
    let path = repo.root.join("file.txt");
    repo.press(&format!(":o {}<ret><space>gS", path.display()))
        .await?;
    repo.wait_for_message("Staged the deletion").await;
    assert_eq!(output(&repo.root, &status), "D  file.txt\nA  new.txt\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn conflicts_are_resolved_in_the_file() -> anyhow::Result<()> {
    let (root, dir) = repository("a\nb\nc\nd\ne\nf\ng\nh\ni\n")?;
    let file = root.join("file.txt");
    let commit = ["commit", "--quiet", "-a", "-m", "Change"];
    helpers::git(&root, &["checkout", "--quiet", "-b", "other"]);
    fs::write(&file, "a\ntheirs 1\nc\nd\ne\nf\ng\ntheirs 2\ni\n")?;
    helpers::git(&root, &commit);
    helpers::git(&root, &["checkout", "--quiet", "-"]);
    helpers::git(&root, &["checkout", "--quiet", "-b", "mine", "other~1"]);
    fs::write(&file, "a\nours 1\nc\nd\ne\nf\ng\nours 2\ni\n")?;
    helpers::git(&root, &commit);
    output(&root, &["merge", "other"]);
    let status = ["status", "--porcelain"];
    assert_eq!(output(&root, &status), "UU file.txt\n");

    let mut repo = Repo::open_in(root, dir, "file.txt")?;
    let conflicted = repo.text();
    repo.press("<space>go").await?;
    repo.wait_for_message("]n goes to the next one").await;
    repo.press("]n<space>ga").await?;
    repo.wait_for_message("1 conflict left").await;
    assert!(repo.text().starts_with("a\nours 1\ntheirs 1\nc\n"));
    // Each choice is one step.
    repo.press("u").await?;
    assert_eq!(repo.text(), conflicted);
    repo.press("gg]n<space>go]n<space>gt").await?;
    repo.wait_for_message("That was the last conflict").await;
    assert_eq!(repo.text(), "a\nours 1\nc\nd\ne\nf\ng\ntheirs 2\ni\n");
    repo.press("<space>gS").await?;
    repo.wait_for_message("Staged '").await;
    assert_eq!(output(&repo.root, &["ls-files", "--unmerged"]), "");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn blame_tells_the_commit_of_a_line() -> anyhow::Result<()> {
    let mut repo = Repo::open("a\nb\nc\n").await?;
    // The lines aren't where they are in the commit any more.
    repo.press("Onew<esc>j<space>gb").await?;
    repo.wait_for(|it| it.screen().contains("First commit"))
        .await;
    assert!(repo.screen().contains("test, 2"));
    repo.press("k").await?;
    assert!(!repo.screen().contains("First commit"));
    repo.press("<space>gb").await?;
    repo.wait_for(|it| it.screen().contains("isn't committed yet"))
        .await;
    Ok(())
}
