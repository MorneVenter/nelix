//! Other programs change, replace and delete the files that are open.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use nelix_term::application::Application;
use nelix_view::{
    Document, current_ref, doc,
    document::DiskStatus,
    editor::{AutoSave, AutoSaveAfterDelay},
};
use tempfile::TempDir;

use super::*;

/// Longer than anything takes, including the regular check that finds what the watcher missed.
const PATIENCE: Duration = Duration::from_secs(20);

struct Editing {
    app: Application,
    path: PathBuf,
    dir: TempDir,
}

impl Editing {
    fn open(text: &str) -> anyhow::Result<Self> {
        Self::with_config(text, test_config())
    }

    fn with_config(text: &str, config: Config) -> anyhow::Result<Self> {
        let dir = tempfile::tempdir()?;
        let path = nelix_stdx::path::canonicalize(dir.path()).join("file.txt");
        fs::write(&path, text)?;
        let app = AppBuilder::new()
            .with_config(config)
            .with_file(&path, None)
            .build()?;
        Ok(Self { app, path, dir })
    }

    async fn press(&mut self, keys: &str) -> anyhow::Result<()> {
        for key in nelix_view::input::parse_macro(keys)? {
            self.app.handle_terminal_events(Ok(helpers::key(key))).await;
        }
        Ok(())
    }

    fn doc(&self) -> &Document {
        self.app.editor.document_by_path(&self.path).unwrap()
    }

    fn text(&self) -> String {
        self.doc().text().to_string()
    }

    fn status(&self) -> DiskStatus {
        self.doc().disk_status()
    }

    async fn wait_until(&mut self, condition: impl Fn(&Self) -> bool) {
        let started = Instant::now();
        while !condition(self) {
            assert!(
                started.elapsed() < PATIENCE,
                "text: {:?}, {:?}, message: {:?}",
                self.text(),
                self.status(),
                self.app.editor.get_status()
            );
            run_event_loop_until_idle(&mut self.app).await;
        }
    }

    /// Long enough for the watcher to report a change.
    async fn run_for_a_while(&mut self) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(1) {
            run_event_loop_until_idle(&mut self.app).await;
        }
    }

    fn on_disk(&self) -> String {
        fs::read_to_string(&self.path).unwrap()
    }

    /// Like many programs save.
    fn replace(&self, text: &str) {
        let new = self.dir.path().join("new");
        fs::write(&new, text).unwrap();
        fs::rename(new, &self.path).unwrap();
    }

    async fn finish(mut self) -> anyhow::Result<()> {
        test_key_sequence(&mut self.app, None, None, false).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unmodified_buffer_follows_changes() -> anyhow::Result<()> {
    let mut editing = Editing::open("one\ntwo\n")?;
    fs::write(&editing.path, "zero\none\ntwo\n")?;
    editing
        .wait_until(|it| it.text() == "zero\none\ntwo\n")
        .await;
    assert!(!editing.doc().is_modified());

    editing.replace("replaced\n");
    editing.wait_until(|it| it.text() == "replaced\n").await;
    editing.replace("replaced again\n");
    editing
        .wait_until(|it| it.text() == "replaced again\n")
        .await;
    assert_eq!(editing.status(), DiskStatus::InStep);

    // Each reload is a step that can be undone, and saved over the file.
    editing.press("u").await?;
    assert_eq!(editing.text(), "replaced\n");
    editing.press(":w<ret>").await?;
    editing.wait_until(|it| it.on_disk() == "replaced\n").await;
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn reloading_keeps_the_place_in_every_split() -> anyhow::Result<()> {
    let lines = |range: std::ops::Range<usize>| -> String {
        range.map(|line| format!("line {line}\n")).collect()
    };
    let mut editing = Editing::open(&lines(0..500))?;
    editing.press("200ggzt<C-w>v300ggzt").await?;
    let places = |editing: &Editing| -> Vec<_> {
        let doc = editing.doc();
        let text = doc.text().slice(..);
        let views = editing.app.editor.tree.views();
        views
            .map(|(view, _)| {
                let cursor = doc.selection(view.id).primary().cursor(text);
                let top = doc.view_offset(view.id).anchor;
                let line = |pos| text.line(text.char_to_line(pos)).to_string();
                (line(cursor), line(top))
            })
            .collect()
    };
    let before = places(&editing);
    assert_eq!(before[0].0, "line 199\n");
    assert_eq!(before[1].0, "line 299\n");

    let new = format!("new\nnew\n{}", lines(0..500));
    fs::write(&editing.path, &new)?;
    editing.wait_until(|it| it.text() == new).await;
    assert_eq!(places(&editing), before);
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_buffer_follows_changes() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    editing.press(":new<ret>ichanged<esc>").await?;
    fs::write(&editing.path, "new\n")?;
    editing.wait_until(|it| it.text() == "new\n").await;
    assert!(doc!(editing.app.editor).path().is_none());
    editing.finish().await
}

async fn keeps_unsaved_changes(change: impl Fn(&Editing)) -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    editing.press("imine <esc>").await?;
    change(&editing);
    editing
        .wait_until(|it| it.status() == DiskStatus::Conflict)
        .await;
    assert_eq!(editing.text(), "mine old\n");
    assert_eq!(editing.doc().disk_mark(), "[conflict]");

    // This doesn't overwrite the file.
    editing.press(":wa<ret><esc>").await?;
    editing.run_for_a_while().await;
    assert_eq!(editing.on_disk(), "theirs\n");
    editing.press("<esc>:w!<ret>").await?;
    editing
        .wait_until(|it| it.status() == DiskStatus::InStep && !it.doc().is_modified())
        .await;
    assert_eq!(editing.on_disk(), "mine old\n");
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn unsaved_changes_are_kept_when_the_file_changes() -> anyhow::Result<()> {
    keeps_unsaved_changes(|editing| fs::write(&editing.path, "theirs\n").unwrap()).await
}

#[tokio::test(flavor = "multi_thread")]
async fn unsaved_changes_are_kept_when_the_file_is_replaced() -> anyhow::Result<()> {
    keeps_unsaved_changes(|editing| editing.replace("theirs\n")).await
}

/// Makes a conflict and opens the choices with `:w`.
async fn conflict() -> anyhow::Result<Editing> {
    let mut editing = Editing::open("old\n")?;
    editing.press("imine <esc>").await?;
    fs::write(&editing.path, "theirs\n")?;
    // The conflict doesn't have to be known yet.
    editing.press(":w<ret>").await?;
    editing
        .wait_until(|it| it.status() == DiskStatus::Conflict)
        .await;
    editing.run_for_a_while().await;
    assert_eq!(editing.on_disk(), "theirs\n");
    Ok(editing)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_can_be_settled_for_the_buffer() -> anyhow::Result<()> {
    let mut editing = conflict().await?;
    editing.press("<down><ret>").await?;
    editing.wait_until(|it| it.on_disk() == "mine old\n").await;
    editing
        .wait_until(|it| it.status() == DiskStatus::InStep && !it.doc().is_modified())
        .await;
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_can_be_settled_for_the_file() -> anyhow::Result<()> {
    let mut editing = conflict().await?;
    editing.press("<down><down><ret>").await?;
    assert_eq!(editing.text(), "theirs\n");
    assert_eq!(editing.status(), DiskStatus::InStep);
    assert!(!editing.doc().is_modified());
    editing.press("u").await?;
    assert_eq!(editing.text(), "mine old\n");
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_versions_in_a_conflict_can_be_compared() -> anyhow::Result<()> {
    let mut editing = conflict().await?;
    editing.press("<ret>").await?;
    let (_, shown) = current_ref!(editing.app.editor);
    let diff = shown.text().to_string();
    assert!(
        diff.ends_with("@@ -1,1 +1,1 @@\n-theirs\n+mine old\n"),
        "{diff}"
    );
    assert_eq!(shown.language_name(), Some("diff"));
    // It can be closed without a warning, and the conflict is still there.
    editing.press(":q<ret>").await?;
    assert_eq!(editing.app.editor.tree.views().count(), 1);
    assert_eq!(editing.status(), DiskStatus::Conflict);
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_ends_when_the_file_is_put_back() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    editing.press("imine <esc>").await?;
    fs::write(&editing.path, "theirs\n")?;
    editing
        .wait_until(|it| it.status() == DiskStatus::Conflict)
        .await;
    fs::write(&editing.path, "old\n")?;
    editing
        .wait_until(|it| it.status() == DiskStatus::InStep)
        .await;
    editing.press(":w<ret>").await?;
    editing.wait_until(|it| it.on_disk() == "mine old\n").await;
    editing.finish().await
}

async fn keeps_a_deleted_file(keys: &str, text: &str) -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    editing.press(keys).await?;
    fs::remove_file(&editing.path)?;
    editing
        .wait_until(|it| it.status() == DiskStatus::Deleted)
        .await;
    assert_eq!(editing.text(), text);
    assert_eq!(editing.doc().disk_mark(), "[deleted]");

    editing.press(":w<ret>").await?;
    editing
        .wait_until(|it| it.status() == DiskStatus::InStep)
        .await;
    assert_eq!(editing.on_disk(), text);
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_file_keeps_its_buffer() -> anyhow::Result<()> {
    keeps_a_deleted_file("", "old\n").await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_file_keeps_its_unsaved_changes() -> anyhow::Result<()> {
    keeps_a_deleted_file("imine <esc>", "mine old\n").await
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_does_not_lose_changes_in_a_conflict() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    editing.press("imine <esc>").await?;
    fs::write(&editing.path, "theirs\n")?;
    editing.press(":wq<ret>").await?;
    editing.run_for_a_while().await;
    assert!(!editing.app.editor.should_close());
    assert_eq!(editing.text(), "mine old\n");
    assert_eq!(editing.on_disk(), "theirs\n");
    editing.press("<esc>").await?;
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_file_can_come_back() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    for text in ["old\n", "new\n"] {
        fs::remove_file(&editing.path)?;
        editing
            .wait_until(|it| it.status() == DiskStatus::Deleted)
            .await;
        fs::write(&editing.path, text)?;
        editing
            .wait_until(|it| it.status() == DiskStatus::InStep)
            .await;
        assert_eq!(editing.text(), text);
    }
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_time_alone_changes_nothing() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    editing.press("imine <esc>").await?;
    let version = editing.doc().version();
    let file = fs::File::options().write(true).open(&editing.path)?;
    file.set_modified(std::time::SystemTime::now() + Duration::from_secs(60))?;
    drop(file);
    editing.run_for_a_while().await;
    assert_eq!(editing.status(), DiskStatus::InStep);
    assert_eq!(editing.doc().version(), version);
    editing.press(":w<ret>").await?;
    editing.wait_until(|it| it.on_disk() == "mine old\n").await;
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn own_saves_are_not_outside_changes() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    for _ in 0..20 {
        editing.press("ia<esc>:w<ret>").await?;
        assert_ne!(editing.status(), DiskStatus::Conflict);
    }
    let text = format!("{}old\n", "a".repeat(20));
    editing.wait_until(|it| it.on_disk() == text).await;
    editing.run_for_a_while().await;
    assert_eq!(editing.text(), text);
    assert_eq!(editing.status(), DiskStatus::InStep);
    helpers::assert_status_not_error(&editing.app.editor);
    editing.finish().await
}

fn auto_save() -> Config {
    let mut config = test_config();
    config.editor.auto_save = AutoSave {
        focus_lost: false,
        after_delay: AutoSaveAfterDelay {
            enable: true,
            timeout: 50,
        },
    };
    config
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_save_does_not_overwrite_changes() -> anyhow::Result<()> {
    let mut editing = Editing::with_config("old\n", auto_save())?;
    // Too soon for the editor to have noticed the change.
    fs::write(&editing.path, "theirs\n")?;
    editing.press("imine <esc>").await?;
    editing
        .wait_until(|it| it.status() == DiskStatus::Conflict)
        .await;
    editing.press("imore <esc>").await?;
    editing.run_for_a_while().await;
    assert_eq!(editing.on_disk(), "theirs\n");
    assert_eq!(editing.text(), "mine more old\n");
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_save_does_not_bring_back_a_deleted_file() -> anyhow::Result<()> {
    let mut editing = Editing::with_config("old\n", auto_save())?;
    fs::remove_file(&editing.path)?;
    editing.press("imine <esc>").await?;
    editing
        .wait_until(|it| it.status() == DiskStatus::Deleted)
        .await;
    editing.run_for_a_while().await;
    assert!(!editing.path.exists());
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_becomes_read_only_is_marked() -> anyhow::Result<()> {
    let mut editing = Editing::open("old\n")?;
    let mut permissions = fs::metadata(&editing.path)?.permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&editing.path, permissions.clone())?;
    // Permissions don't stop root.
    let readonly = nelix_stdx::faccess::readonly(&editing.path);
    editing.run_for_a_while().await;
    editing.wait_until(|it| it.doc().readonly == readonly).await;
    assert_eq!(editing.text(), "old\n");

    #[allow(clippy::permissions_set_readonly_false)] // it is deleted right after
    permissions.set_readonly(false);
    fs::set_permissions(&editing.path, permissions)?;
    editing.wait_until(|it| !it.doc().readonly).await;
    editing.finish().await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_symlink_follows_its_target() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = nelix_stdx::path::canonicalize(dir.path());
    fs::create_dir(root.join("elsewhere"))?;
    let (path, target) = (root.join("link.txt"), root.join("elsewhere/target.txt"));
    fs::write(&target, "old\n")?;
    std::os::unix::fs::symlink(&target, &path)?;
    let app = AppBuilder::new().with_file(&path, None).build()?;
    let mut editing = Editing { app, path, dir };
    fs::write(&target, "new\n")?;
    editing.wait_until(|it| it.text() == "new\n").await;

    // The link leads to another file now.
    fs::write(root.join("other.txt"), "other\n")?;
    fs::remove_file(&editing.path)?;
    std::os::unix::fs::symlink("other.txt", &editing.path)?;
    editing.wait_until(|it| it.text() == "other\n").await;
    fs::write(root.join("other.txt"), "changed\n")?;
    editing.wait_until(|it| it.text() == "changed\n").await;
    editing.finish().await
}

fn git(folder: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(folder)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {args:?}: {error}");
}

const FILES: usize = 50;

fn numbered(root: &Path, number: usize) -> PathBuf {
    let folder = root.join(format!("folder{}", number % 5));
    folder.join(format!("{number}.txt"))
}

fn head(doc: &Document) -> Option<String> {
    doc.version_control_head().map(|head| head.to_string())
}

/// Opens many files of a repository with the branches `main` and `feature/other`, which is
/// checked out.
fn open_repository() -> anyhow::Result<(Editing, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let root = nelix_stdx::path::canonicalize(dir.path());
    let write = |text: &str| {
        for number in 0..FILES {
            let path = numbered(&root, number);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("{text} {number}\n")).unwrap();
        }
    };
    git(&root, &["init", "--quiet", "--initial-branch=main"]);
    git(&root, &["config", "core.autocrlf", "false"]);
    write("main");
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "main"]);
    git(&root, &["checkout", "--quiet", "-b", "feature/other"]);
    write("other");
    git(&root, &["commit", "--quiet", "-am", "other"]);

    let mut builder = AppBuilder::new();
    for number in 0..FILES {
        builder = builder.with_file(numbered(&root, number), None);
    }
    let editing = Editing {
        app: builder.build()?,
        path: numbered(&root, 7),
        dir,
    };
    assert_eq!(head(editing.doc()).as_deref(), Some("feature/other"));
    Ok((editing, root))
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_branches_right_after_opening_is_noticed() -> anyhow::Result<()> {
    let (mut editing, root) = open_repository()?;
    git(&root, &["checkout", "--quiet", "main"]);
    editing
        .wait_until(|it| {
            let mut docs = it.app.editor.documents();
            docs.all(|doc| {
                doc.path().is_none()
                    || head(doc).as_deref() == Some("main")
                        && doc.text().to_string().starts_with("main")
            })
        })
        .await;
    editing.finish().await
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_branches_updates_every_buffer() -> anyhow::Result<()> {
    let (mut editing, root) = open_repository()?;
    let path = |number| numbered(&root, number);
    let edit = format!(":o {}<ret>imine <esc>", path(7).display());
    editing.press(&edit).await?;

    for (branch, text) in [("main", "main"), ("feature/other", "other")] {
        // Git won't overwrite changes, but the ones in the buffer aren't saved.
        git(&root, &["checkout", "--quiet", branch]);
        editing
            .wait_until(|it| {
                (0..FILES).all(|number| {
                    let doc = it.app.editor.document_by_path(path(number)).unwrap();
                    let up_to_date = if number == 7 {
                        let conflict = text == "main";
                        *doc.text() == "mine other 7\n"
                            && (doc.disk_status() == DiskStatus::Conflict) == conflict
                    } else {
                        *doc.text() == format!("{text} {number}\n")
                    };
                    up_to_date && head(doc).as_deref() == Some(branch)
                })
            })
            .await;
    }

    // Other commands change what counts as changed.
    let hunks = |it: &Editing| {
        let doc = it.app.editor.document_by_path(path(1)).unwrap();
        doc.diff_handle().map(|diff| diff.load().len())
    };
    editing.wait_until(|it| hunks(it) == Some(0)).await;
    git(&root, &["reset", "--quiet", "--soft", "main"]);
    editing.wait_until(|it| hunks(it) == Some(1)).await;
    git(&root, &["commit", "--quiet", "-m", "again"]);
    editing.wait_until(|it| hunks(it) == Some(0)).await;
    editing.finish().await
}
