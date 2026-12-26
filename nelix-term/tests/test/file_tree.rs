//! The file tree, with real files.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use nelix_term::application::Application;
use nelix_view::{
    doc,
    document::Mode,
    editor::{FileTreePosition, NerdFonts},
    graphics::Modifier,
};
use tempfile::TempDir;

use super::*;

/// Longer than anything takes, including the regular check that finds what the watcher missed.
const PATIENCE: Duration = Duration::from_secs(20);

struct Project {
    app: Application,
    root: PathBuf,
    _dir: TempDir,
}

/// Makes a workspace with empty files. Those that end with `/` are folders.
fn workspace(files: &[&str]) -> anyhow::Result<(PathBuf, TempDir)> {
    let dir = tempfile::tempdir()?;
    let root = nelix_stdx::path::canonicalize(dir.path()).join("project");
    // It marks a workspace.
    fs::create_dir_all(root.join(".nelix"))?;
    for file in files {
        let path = root.join(file);
        if file.ends_with('/') {
            fs::create_dir_all(path)?;
        } else {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, format!("{file}\n"))?;
        }
    }
    Ok((root, dir))
}

impl Project {
    /// Edits the first of `files`, with the tree open and the selection on that file.
    async fn open(files: &[&str]) -> anyhow::Result<Self> {
        let (root, dir) = workspace(files)?;
        Self::open_in(root, dir, files[0]).await
    }

    async fn open_in(root: PathBuf, dir: TempDir, file: &str) -> anyhow::Result<Self> {
        let app = AppBuilder::new().with_file(root.join(file), None).build()?;
        let mut project = Self {
            app,
            root,
            _dir: dir,
        };
        // The setting folder is only noise here.
        project.press("<space>e.").await?;
        let name = Path::new(file).file_name().unwrap().to_str().unwrap();
        project.wait_for(|it| it.selected() == name).await;
        Ok(project)
    }

    async fn press(&mut self, keys: &str) -> anyhow::Result<()> {
        for key in nelix_view::input::parse_macro(keys)? {
            self.app.handle_terminal_events(Ok(helpers::key(key))).await;
        }
        Ok(())
    }

    async fn mouse(&mut self, kind: MouseEventKind, column: u16, row: u16) {
        let event = helpers::mouse(kind, column, row);
        self.app.handle_terminal_events(Ok(event)).await;
    }

    async fn click(&mut self, name: &str) {
        let row = self.row_of(name);
        for kind in [MouseEventKind::Down, MouseEventKind::Up] {
            self.mouse(kind(MouseButton::Left), 5, row).await;
        }
    }

    async fn wait_for(&mut self, condition: impl Fn(&Self) -> bool) {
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

    async fn wait_for_rows(&mut self, rows: &[&str]) {
        self.wait_for(|it| it.rows() == rows).await;
    }

    async fn wait_for_message(&mut self, message: &str) {
        self.wait_for(|it| it.message().contains(message)).await;
    }

    async fn wait_for_question(&mut self, question: &str) {
        self.wait_for(|it| it.screen().contains(question)).await;
    }

    fn message(&self) -> String {
        let status = self.app.editor.get_status();
        status.map_or_else(String::new, |(text, _)| text.to_string())
    }

    fn line(&self, row: u16, columns: std::ops::Range<u16>) -> String {
        let screen = self.app.screen();
        columns
            .map(|column| screen.get(column, row).unwrap().symbol.as_str())
            .collect()
    }

    fn screen(&self) -> String {
        let area = *self.app.screen().area();
        let lines = (0..area.height).map(|row| self.line(row, 0..area.width));
        let lines: Vec<_> = lines.map(|line| line.trim_end().to_owned()).collect();
        lines.join("\n")
    }

    /// The rows below the workspace, without the marks at the sides.
    fn rows(&self) -> Vec<String> {
        let Some(area) = self.app.editor.tree.sidebar_area() else {
            return Vec::new();
        };
        let rows = area.top() + 1..area.bottom() - 1;
        rows.map(|row| self.line(row, 1..area.right() - 2).trim_end().to_owned())
            .filter(|row| !row.is_empty())
            .collect()
    }

    /// Where the row with `name` is on the screen.
    fn row_of(&self, name: &str) -> u16 {
        let area = self.app.editor.tree.sidebar_area().unwrap();
        let is_it = |row: &u16| {
            let line = self.line(*row, 1..area.right() - 2);
            line.trim_start_matches([' ', '▾', '▸']).trim_end() == name
        };
        let mut rows = area.top()..area.bottom();
        rows.find(is_it).unwrap_or_else(|| panic!("no {name}"))
    }

    fn selected(&self) -> String {
        let Some(area) = self.app.editor.tree.sidebar_area() else {
            return String::new();
        };
        // The last column of the names, where there is only the style of the line.
        let style = |row| {
            let cell = self.app.screen().get(area.right() - 3, row).unwrap();
            (cell.bg, cell.modifier)
        };
        let empty_row = area.bottom() - 2;
        let row = (area.top()..empty_row)
            .find(|row| style(*row) != style(empty_row))
            .unwrap_or(area.top());
        let line = self.line(row, 1..area.right() - 2);
        line.trim_matches([' ', '▾', '▸']).to_owned()
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap()
    }

    fn exists(&self, file: &str) -> bool {
        self.root.join(file).exists()
    }

    /// The file being edited.
    fn current_file(&self) -> PathBuf {
        let path = doc!(self.app.editor).path().unwrap();
        path.strip_prefix(&self.root).unwrap().to_owned()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn it_shows_the_current_file_in_its_folder() -> anyhow::Result<()> {
    let files = ["src/ui/menu.rs", "src/main.rs", "docs/a.md", "Cargo.toml"];
    let mut project = Project::open(&files).await?;
    project
        .wait_for_rows(&[
            "▸ docs",
            "▾ src",
            "  ▾ ui",
            "      menu.rs",
            "    main.rs",
            "  Cargo.toml",
        ])
        .await;
    assert_eq!(project.selected(), "menu.rs");

    // It closes, and is the same when opened again.
    project.press("<space>e").await?;
    assert_eq!(project.app.editor.tree.sidebar_area(), None);
    project.press("<space>e").await?;
    project.wait_for(|it| it.rows().len() == 6).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn files_open_in_the_editor_and_in_splits() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b/c.txt", "b/d.txt"]).await?;
    project.press("gg").await?;
    assert_eq!(project.selected(), "project");
    project.press("jl").await?;
    project
        .wait_for_rows(&["▾ b", "    c.txt", "    d.txt", "  a.txt"])
        .await;
    // The first goes to the folder's first file, and the second back to the folder.
    project.press("lh").await?;
    assert_eq!(project.selected(), "b");
    project.press("h").await?;
    project.wait_for_rows(&["▸ b", "  a.txt"]).await;

    project.press("<ret>").await?;
    project.wait_for(|it| it.rows().len() == 4).await;
    project.press("j<ret>").await?;
    assert_eq!(project.current_file(), Path::new("b/c.txt"));
    // The keys are for the text now.
    project.press("x").await?;
    project.app.editor.enter_normal_mode();
    assert_eq!(project.selected(), "c.txt");

    project.press("<space>ejs").await?;
    assert_eq!(project.current_file(), Path::new("b/d.txt"));
    project.press("<space>ejS").await?;
    assert_eq!(project.current_file(), Path::new("a.txt"));
    assert_eq!(project.app.editor.tree.views().count(), 3);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_do_not_reach_the_text() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    project.press("iwm~<del>").await?;
    assert_eq!(project.app.editor.mode(), Mode::Normal);
    assert_eq!(doc!(project.app.editor).text().to_string(), "a.txt\n");

    project.press("<esc>ix<esc>").await?;
    assert_eq!(doc!(project.app.editor).text().to_string(), "xa.txt\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn window_keys_go_to_the_tree_and_back() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    // Only the tree understands "j" as the next file.
    project.press("<C-w>l").await?;
    project.press("<C-w>v<C-w>h").await?;
    project.press("<C-w>hj").await?;
    assert_eq!(project.selected(), "b.txt");

    let views: Vec<_> = project.app.editor.tree.traverse().map(|it| it.0).collect();
    project.press("<C-w>w").await?;
    assert_eq!(project.app.editor.tree.focus, views[0]);
    project.press("<C-w>w").await?;
    assert_eq!(project.app.editor.tree.focus, views[1]);
    project.press("<C-w>wk").await?;
    assert_eq!(project.selected(), "a.txt");

    project.press("<C-w>q").await?;
    assert_eq!(project.app.editor.tree.sidebar_area(), None);
    assert_eq!(project.app.editor.tree.views().count(), 2);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_menu_returns_to_the_tree() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    project.press("<space><esc>j").await?;
    assert_eq!(project.selected(), "b.txt");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn it_follows_the_document_in_the_editor() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b/c/d.txt"]).await?;
    let path = project.root.join("b/c/d.txt");
    project
        .press(&format!("<esc>:o {}<ret>", path.display()))
        .await?;
    project.wait_for(|it| it.selected() == "d.txt").await;
    project
        .wait_for_rows(&["▾ b", "  ▾ c", "      d.txt", "  a.txt"])
        .await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn creates_files_and_folders() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b/c.txt"]).await?;
    // Beside the file, with the folder that is missing.
    project.press("anew/file.txt<ret>").await?;
    project.wait_for(|it| it.selected() == "file.txt").await;
    assert_eq!(project.read("new/file.txt"), "");
    assert_eq!(project.current_file(), Path::new("a.txt"));

    // In the selected folder.
    project.press("ggjainner/<ret>").await?;
    project.wait_for(|it| it.selected() == "inner").await;
    assert!(project.root.join("b/inner").is_dir());

    project.press("ac.txt<ret>").await?;
    project.wait_for(|it| it.exists("b/inner/c.txt")).await;
    project.wait_for(|it| it.selected() == "c.txt").await;
    project.press("ac.txt<ret>").await?;
    project.wait_for_message("'c.txt' already exists").await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_takes_the_open_file_along() -> anyhow::Result<()> {
    let mut project = Project::open(&["b/a.txt", "c.txt"]).await?;
    project.press("<esc>ix<esc><space>e").await?;
    // The old name is filled in.
    project.press("r2<ret>").await?;
    project.wait_for(|it| it.exists("b/a.txt2")).await;
    project.wait_for(|it| it.selected() == "a.txt2 [+]").await;
    assert_eq!(project.current_file(), Path::new("b/a.txt2"));

    // With its folder too.
    project.press("hr<C-u>d<ret>").await?;
    project.wait_for(|it| it.exists("d/a.txt2")).await;
    project.wait_for(|it| it.selected() == "d").await;
    assert_eq!(project.current_file(), Path::new("d/a.txt2"));
    assert_eq!(doc!(project.app.editor).text().to_string(), "xb/a.txt\n");
    assert!(!project.exists("b"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_case_of_a_name_can_change() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    project.press("r<C-u>A.txt<ret>").await?;
    project.wait_for_rows(&["  A.txt", "  b.txt"]).await;
    assert_eq!(project.current_file(), Path::new("A.txt"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_asks_before_it_replaces() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    project.press("r<C-u>b.txt<ret>").await?;
    project.wait_for_question("'b.txt' already exists").await;
    // The first answer does nothing.
    project.press("<ret>").await?;
    run_event_loop_until_idle(&mut project.app).await;
    assert_eq!(project.read("b.txt"), "b.txt\n");
    assert!(project.exists("a.txt"));

    project.press("r<C-u>b.txt<ret>").await?;
    project.wait_for_question("'b.txt' already exists").await;
    project.press("<down><ret>").await?;
    project.wait_for(|it| !it.exists("a.txt")).await;
    assert_eq!(project.read("b.txt"), "a.txt\n");
    project.wait_for_rows(&["  b.txt"]).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn copies_and_moves_marked_files() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt", "c.txt", "to/"]).await?;
    project.press("vvyggjp").await?;
    project.wait_for(|it| it.exists("to/b.txt")).await;
    assert_eq!(project.read("to/a.txt"), "a.txt\n");
    assert!(project.exists("a.txt") && project.exists("b.txt"));
    assert!(!project.exists("to/c.txt"));

    // Beside the original.
    project.wait_for(|it| it.selected() == "b.txt").await;
    project.press("yp").await?;
    project.wait_for(|it| it.exists("to/b copy.txt")).await;

    project.press("Gxggjp").await?;
    project.wait_for(|it| it.exists("to/c.txt")).await;
    assert!(!project.exists("c.txt"));
    project
        .wait_for_rows(&[
            "▾ to",
            "    a.txt",
            "    b copy.txt",
            "    b.txt",
            "    c.txt",
            "  a.txt",
            "  b.txt",
        ])
        .await;
    // It was moved, so there is nothing to paste again.
    project.press("p").await?;
    project.wait_for_message("Copy with y").await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn what_failed_to_move_can_be_pasted_elsewhere() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "sub/", "to/"]).await?;
    // A folder can't go inside itself, but the file beside it can.
    project.press("ggjvGvxggjp").await?;
    project.wait_for_message("but failed: 'sub'").await;
    assert!(project.exists("sub/a.txt") && !project.exists("a.txt"));

    project.wait_for(|it| it.selected() == "a.txt").await;
    project.press("Gp").await?;
    project.wait_for(|it| it.selected() == "sub").await;
    assert!(project.exists("to/sub/a.txt"));
    assert!(!project.exists("sub"));
    project.press("p").await?;
    project.wait_for_message("Copy with y").await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn pasting_can_skip_what_is_already_there() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt", "to/a.txt"]).await?;
    project.press("vvxggjp").await?;
    project.wait_for_question("'a.txt' already exists").await;
    project.press("<down><down><ret>").await?;
    project.wait_for(|it| it.exists("to/b.txt")).await;
    assert_eq!(project.read("to/a.txt"), "to/a.txt\n");
    assert!(project.exists("a.txt"));
    assert!(!project.exists("b.txt"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn deletes_permanently_only_after_asking() -> anyhow::Result<()> {
    let mut project = Project::open(&["b/a.txt", "b/c.txt", "d.txt"]).await?;
    project.press("<esc>ix<esc><space>ehD").await?;
    project.wait_for_question("Delete 'b' permanently?").await;
    project.wait_for_question("unsaved changes").await;
    project.press("<esc>").await?;
    run_event_loop_until_idle(&mut project.app).await;
    assert!(project.exists("b/a.txt"));

    project.press("D<down><ret>").await?;
    project.wait_for_rows(&["  d.txt"]).await;
    project.wait_for_message("Deleted 'b'").await;
    assert!(!project.exists("b"));
    // What wasn't saved is still there.
    assert_eq!(doc!(project.app.editor).text().to_string(), "xb/a.txt\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_workspace_itself_is_safe() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt"]).await?;
    for keys in ["ggd", "D", "x", "y"] {
        project.press(keys).await?;
        project.wait_for_message("Select a file or folder").await;
        project.app.editor.clear_status();
    }
    project.press("r").await?;
    project.wait_for_message("can't be renamed").await;
    Ok(())
}

/// Runs the ignored test `name` in a process with its own environment.
fn run_with_env(name: &str, set: &[(&str, &Path)]) {
    let output = Command::new(env::current_exe().unwrap())
        .args([name, "--exact", "--ignored"])
        .env_remove("SSH_CONNECTION")
        .env_remove("SSH_TTY")
        .envs(set.iter().copied())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("1 passed"), "{stdout}");
}

#[test]
fn moves_to_the_trash() {
    let data = tempfile::tempdir().unwrap();
    let name = "test::file_tree::moves_to_the_trash_here";
    run_with_env(name, &[("XDG_DATA_HOME", data.path())]);
    // Elsewhere the system decides where the trash is.
    if cfg!(all(unix, not(target_os = "macos"))) {
        let files = data.path().join("Trash/files");
        let text = fs::read_to_string(files.join("nelix-test-a.txt")).unwrap();
        assert_eq!(text, "nelix-test-a.txt\n");
        assert!(files.join("nelix-test-b/c.txt").exists());
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "started by moves_to_the_trash"]
async fn moves_to_the_trash_here() -> anyhow::Result<()> {
    let files = ["nelix-test-a.txt", "nelix-test-b/c.txt", "d.txt"];
    let mut project = Project::open(&files).await?;
    project.press("ggjvGvd").await?;
    project.wait_for_rows(&["  d.txt"]).await;
    project.wait_for_message("Moved 2 items to the trash").await;
    assert!(!project.exists("nelix-test-a.txt") && !project.exists("nelix-test-b"));
    Ok(())
}

#[test]
fn asks_before_deleting_where_there_is_no_trash() {
    let name = "test::file_tree::asks_before_deleting_over_ssh";
    run_with_env(
        name,
        &[("SSH_CONNECTION", Path::new("1.2.3.4 1 5.6.7.8 22"))],
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "started by asks_before_deleting_where_there_is_no_trash"]
async fn asks_before_deleting_over_ssh() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    project.press("d").await?;
    project
        .wait_for_question("There is no trash over SSH")
        .await;
    assert!(project.exists("a.txt"));
    project.press("<down><ret>").await?;
    project.wait_for_rows(&["  b.txt"]).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn shows_what_other_programs_do() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b/c.txt", "d.txt"]).await?;
    project.press("ggjlG").await?;
    project
        .wait_for_rows(&["▾ b", "    c.txt", "  a.txt", "  d.txt"])
        .await;
    fs::rename(project.root.join("b/c.txt"), project.root.join("b/e.txt"))?;
    fs::write(project.root.join("aa.txt"), "")?;
    project
        .wait_for_rows(&["▾ b", "    e.txt", "  a.txt", "  aa.txt", "  d.txt"])
        .await;
    // The selection stays on the file, not on the row.
    assert_eq!(project.selected(), "d.txt");

    fs::remove_dir_all(project.root.join("b"))?;
    project
        .wait_for_rows(&["  a.txt", "  aa.txt", "  d.txt"])
        .await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn hidden_and_ignored_files_are_dimmed_or_left_out() -> anyhow::Result<()> {
    let files = ["a.txt", "b.log", ".hidden"];
    let (root, dir) = workspace(&files)?;
    helpers::git(&root, &["init", "--quiet"]);
    fs::write(root.join(".gitignore"), "*.log\n")?;
    let mut project = Project::open_in(root, dir, "a.txt").await?;
    project.wait_for_rows(&["  a.txt"]).await;

    project.press(".").await?;
    project
        .wait_for_rows(&[
            "▸ .git",
            "▸ .nelix",
            "  .gitignore",
            "  .hidden",
            "  a.txt",
            "  b.log",
        ])
        .await;
    let style = |name| {
        let cell = project.app.screen().get(5, project.row_of(name)).unwrap();
        (cell.fg, cell.modifier.contains(Modifier::BOLD))
    };
    assert_eq!(style("b.log"), style(".hidden"));
    assert_ne!(style("b.log"), style("a.txt"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_filter_finds_files_in_closed_folders() -> anyhow::Result<()> {
    let files = ["a.txt", "src/ui/menu.rs", "src/ui/prompt.rs", "src/menu.md"];
    let mut project = Project::open(&files).await?;
    project.press("/menu").await?;
    project
        .wait_for_rows(&["▾ src", "  ▾ ui", "      menu.rs", "    menu.md"])
        .await;
    project.wait_for(|it| it.selected() == "menu.rs").await;
    // Enter leaves the filter, and the next opens the file.
    project.press("<ret><ret>").await?;
    assert_eq!(project.current_file(), Path::new("src/ui/menu.rs"));

    project.press("<space>e<esc>").await?;
    project.wait_for(|it| it.rows().len() > 4).await;
    assert_eq!(project.selected(), "menu.rs");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn shows_what_changed_since_the_last_commit() -> anyhow::Result<()> {
    let (root, dir) = workspace(&["a.txt", "b/c.txt", "d.txt"])?;
    helpers::git(&root, &["init", "--quiet"]);
    helpers::git(&root, &["add", "."]);
    helpers::git(&root, &["commit", "--quiet", "-m", "first"]);
    let mut project = Project::open_in(root, dir, "a.txt").await?;

    let mark = |project: &Project, name: &str| {
        let area = project.app.editor.tree.sidebar_area().unwrap();
        project.line(project.row_of(name), area.right() - 2..area.right() - 1)
    };
    assert_eq!(mark(&project, "a.txt"), " ");
    fs::write(project.root.join("a.txt"), "changed\n")?;
    fs::write(project.root.join("b/new.txt"), "")?;
    project.wait_for(|it| mark(it, "a.txt") == "~").await;
    // A folder shows that there is something inside.
    project.wait_for(|it| mark(it, "b") != " ").await;
    assert_eq!(mark(&project, "d.txt"), " ");
    // It goes to changes in closed folders too.
    project.press("gg]g").await?;
    project.wait_for(|it| it.selected() == "new.txt").await;
    project.press("]g").await?;
    assert_eq!(project.selected(), "a.txt");
    project.press("]g").await?;
    project.wait_for_message("No more changed files").await;
    project.press("[g").await?;
    assert_eq!(project.selected(), "new.txt");

    let root = project.root.clone();
    helpers::git(&root, &["add", "."]);
    project.wait_for(|it| mark(it, "a.txt") == "✓").await;
    project.wait_for(|it| mark(it, "b") == "✓").await;
    helpers::git(&root, &["commit", "--quiet", "-m", "second"]);
    project.wait_for(|it| mark(it, "a.txt") == " ").await;
    project.wait_for(|it| mark(it, "b") == " ").await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn copies_the_path() -> anyhow::Result<()> {
    let mut project = Project::open(&["b/a.txt"]).await?;
    project.press("Y").await?;
    project.wait_for_message("Copied the path of 'a.txt'").await;
    let editor = &project.app.editor;
    let text = editor.registers.first('+', editor).unwrap().into_owned();
    assert_eq!(Path::new(&text), project.root.join("b").join("a.txt"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn shows_its_keys() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    project.press("?").await?;
    project.wait_for_question("delete permanently").await;
    // The key only closes it.
    project.press("j").await?;
    assert_eq!(project.selected(), "a.txt");
    assert!(!project.screen().contains("delete permanently"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_mouse_opens_files_and_changes_the_width() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b/c.txt"]).await?;
    project.click("b").await;
    project
        .wait_for_rows(&["▾ b", "    c.txt", "  a.txt"])
        .await;
    project.click("c.txt").await;
    assert_eq!(project.current_file(), Path::new("b/c.txt"));

    let left = MouseButton::Left;
    let area = project.app.editor.tree.sidebar_area().unwrap();
    let border = area.right() - 1;
    project.mouse(MouseEventKind::Down(left), border, 5).await;
    project
        .mouse(MouseEventKind::Drag(left), border + 10, 5)
        .await;
    project
        .mouse(MouseEventKind::Up(left), border + 10, 5)
        .await;
    let new = project.app.editor.tree.sidebar_area().unwrap();
    assert_eq!(new.width, area.width + 10);

    // A click on the text takes the keys back to it.
    project
        .mouse(MouseEventKind::Down(left), new.right() + 10, 1)
        .await;
    project
        .mouse(MouseEventKind::Up(left), new.right() + 10, 1)
        .await;
    project.press("ix<esc>").await?;
    assert!(doc!(project.app.editor).is_modified());
    Ok(())
}

/// A project in an editor with other settings. The tree is still closed.
fn project_with(
    files: &[&str],
    change: impl FnOnce(&mut nelix_view::editor::Config),
) -> anyhow::Result<Project> {
    let (root, dir) = workspace(files)?;
    let mut config = helpers::test_config();
    change(&mut config.editor);
    let app = AppBuilder::new()
        .with_config(config)
        .with_file(root.join(files[0]), None)
        .build()?;
    Ok(Project {
        app,
        root,
        _dir: dir,
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn it_can_be_on_the_right() -> anyhow::Result<()> {
    let mut project = project_with(&["a.txt", "b.txt"], |config| {
        config.file_tree_position = FileTreePosition::Right;
    })?;
    project.press("<space>e").await?;
    project.wait_for(|it| it.screen().contains("b.txt")).await;
    let screen_width = project.app.screen().area().width;
    let area = project.app.editor.tree.sidebar_area().unwrap();
    assert_eq!(area.right(), screen_width);
    assert!(project.line(area.y, area.x..area.right()).starts_with('│'));

    // The window keys are mirrored: this goes to the text, and to the tree again.
    project.press("<C-w>hix<esc>").await?;
    assert!(doc!(project.app.editor).is_modified());
    project.press("<C-w>lj<ret>").await?;
    assert_eq!(project.current_file(), Path::new("b.txt"));

    // Dragging the border to the left makes it wider.
    let left = MouseButton::Left;
    for (kind, column) in [
        (MouseEventKind::Down(left), area.x),
        (MouseEventKind::Drag(left), area.x - 5),
        (MouseEventKind::Up(left), area.x - 5),
    ] {
        project.mouse(kind, column, 5).await;
    }
    let new = project.app.editor.tree.sidebar_area().unwrap();
    assert_eq!((new.width, new.right()), (area.width + 5, screen_width));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn it_can_float_until_a_file_is_opened() -> anyhow::Result<()> {
    let mut project = project_with(&["a.txt", "b.txt"], |config| {
        config.file_tree_position = FileTreePosition::Floating;
    })?;
    project.press("<space>e").await?;
    project.wait_for(|it| it.screen().contains("b.txt")).await;
    assert_eq!(project.app.editor.tree.sidebar_area(), None);
    assert!(project.screen().contains("╭─ Files ─"));

    project.press("j<ret>").await?;
    assert_eq!(project.current_file(), Path::new("b.txt"));
    assert!(!project.screen().contains("─ Files ─"));

    project.press("<space>e").await?;
    assert!(project.screen().contains("─ Files ─"));
    // Clicking beside it closes it too.
    project
        .mouse(MouseEventKind::Down(MouseButton::Left), 0, 0)
        .await;
    assert!(!project.screen().contains("─ Files ─"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn letters_open_files_and_folders() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b/c/d.txt", "b/e.txt"]).await?;
    project.press("ggjo").await?;
    project
        .wait_for_rows(&["▾ b", "  ▸ c", "    e.txt", "  a.txt"])
        .await;
    project.press("o").await?;
    project.wait_for_rows(&["▸ b", "  a.txt"]).await;
    project.press("E").await?;
    let all = ["▾ b", "  ▾ c", "      d.txt", "    e.txt", "  a.txt"];
    project.wait_for_rows(&all).await;
    project.press("jjP").await?;
    assert_eq!(project.selected(), "c");
    project.press("W").await?;
    project.wait_for_rows(&["▸ b", "  a.txt"]).await;
    assert_eq!(project.selected(), "b");
    project.press("jcq").await?;
    assert_eq!(project.app.editor.tree.sidebar_area(), None);
    project.press("<space>epo").await?;
    project.wait_for(|it| it.rows().len() == 3).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn it_moves_when_the_setting_changes() -> anyhow::Result<()> {
    let mut project = Project::open(&["a.txt", "b.txt"]).await?;
    assert_eq!(project.app.editor.tree.sidebar_area().unwrap().x, 0);
    project
        .press("<esc>:set file-tree-position right<ret>")
        .await?;
    let is_right = |it: &Project| {
        let area = it.app.editor.tree.sidebar_area();
        area.is_some_and(|area| area.x > 0)
    };
    project.wait_for(is_right).await;
    project
        .press(":set file-tree-position floating<ret>")
        .await?;
    project
        .wait_for(|it| it.app.editor.tree.sidebar_area().is_none())
        .await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn files_and_folders_have_icons() -> anyhow::Result<()> {
    let mut project = project_with(&["a.rs", "b/c.rs"], |config| {
        config.nerd_fonts = NerdFonts::Always;
    })?;
    project.press("<space>e.").await?;
    project
        .wait_for_rows(&["\u{f114} b", "\u{e7a8} a.rs"])
        .await;
    project.press("kl").await?;
    project
        .wait_for_rows(&["\u{f115} b", "  \u{e7a8} c.rs", "\u{e7a8} a.rs"])
        .await;
    Ok(())
}
