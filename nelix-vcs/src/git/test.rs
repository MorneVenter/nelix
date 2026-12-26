use std::{fs::File, io::Write, path::Path, process::Command};

use tempfile::TempDir;

use crate::git;

fn exec_git_cmd(args: &str, git_dir: &Path) {
    let res = Command::new("git")
        .arg("-C")
        .arg(git_dir) // execute the git command in this directory
        .args(args.split_whitespace())
        .env_remove("GIT_DIR")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .env("GIT_TERMINAL_PROMPT", "false")
        .env("GIT_AUTHOR_DATE", "2000-01-01 00:00:00 +0000")
        .env("GIT_AUTHOR_EMAIL", "author@example.com")
        .env("GIT_AUTHOR_NAME", "author")
        .env("GIT_COMMITTER_DATE", "2000-01-02 00:00:00 +0000")
        .env("GIT_COMMITTER_EMAIL", "committer@example.com")
        .env("GIT_COMMITTER_NAME", "committer")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "commit.gpgsign")
        .env("GIT_CONFIG_VALUE_0", "false")
        .env("GIT_CONFIG_KEY_1", "init.defaultBranch")
        .env("GIT_CONFIG_VALUE_1", "main")
        .output()
        .unwrap_or_else(|_| panic!("`git {args}` failed"));
    if !res.status.success() {
        println!("{}", String::from_utf8_lossy(&res.stdout));
        eprintln!("{}", String::from_utf8_lossy(&res.stderr));
        panic!("`git {args}` failed (see output above)")
    }
}

fn create_commit(repo: &Path, add_modified: bool) {
    if add_modified {
        exec_git_cmd("add -A", repo);
    }
    exec_git_cmd("commit -m message", repo);
}

fn empty_git_repo() -> TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir for git testing");
    exec_git_cmd("init", tmp.path());
    exec_git_cmd("config user.email test@example.com", tmp.path());
    exec_git_cmd("config user.name nelix-test", tmp.path());
    tmp
}

#[test]
fn missing_file() {
    let temp_git = empty_git_repo();
    let file = temp_git.path().join("file.txt");
    File::create(&file).unwrap().write_all(b"foo").unwrap();

    assert!(git::get_diff_base(&file, true).is_err());
}

#[test]
fn unmodified_file() {
    let temp_git = empty_git_repo();
    let file = temp_git.path().join("file.txt");
    let contents = b"foo".as_slice();
    File::create(&file).unwrap().write_all(contents).unwrap();
    create_commit(temp_git.path(), true);
    assert_eq!(
        git::get_diff_base(&file, true).unwrap(),
        Vec::from(contents)
    );
}

#[test]
fn modified_file() {
    let temp_git = empty_git_repo();
    let file = temp_git.path().join("file.txt");
    let contents = b"foo".as_slice();
    File::create(&file).unwrap().write_all(contents).unwrap();
    create_commit(temp_git.path(), true);
    File::create(&file).unwrap().write_all(b"bar").unwrap();

    assert_eq!(
        git::get_diff_base(&file, true).unwrap(),
        Vec::from(contents)
    );
}

/// Test that `get_file_head` does not return content for a directory.
/// This is important to correctly cover cases where a directory is removed and replaced by a file.
/// If the contents of the directory object were returned a diff between a path and the directory children would be produced.
#[test]
fn directory() {
    let temp_git = empty_git_repo();
    let dir = temp_git.path().join("file.txt");
    std::fs::create_dir(&dir).expect("");
    let file = dir.join("file.txt");
    let contents = b"foo".as_slice();
    File::create(file).unwrap().write_all(contents).unwrap();

    create_commit(temp_git.path(), true);

    std::fs::remove_dir_all(&dir).unwrap();
    File::create(&dir).unwrap().write_all(b"bar").unwrap();
    assert!(git::get_diff_base(&dir, true).is_err());
}

/// Test that `get_diff_base` resolves symlinks so that the same diff base is
/// used as the target file.
///
/// This is important to correctly cover cases where a symlink is removed and
/// replaced by a file. If the contents of the symlink object were returned
/// a diff between a literal file path and the actual file content would be
/// produced (bad ui).
#[cfg(any(unix, windows))]
#[test]
fn symlink() {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(not(unix))]
    use std::os::windows::fs::symlink_file as symlink;

    let temp_git = empty_git_repo();
    let file = temp_git.path().join("file.txt");
    let contents = Vec::from(b"foo");
    File::create(&file).unwrap().write_all(&contents).unwrap();
    let file_link = temp_git.path().join("file_link.txt");

    symlink("file.txt", &file_link).unwrap();
    create_commit(temp_git.path(), true);

    assert_eq!(git::get_diff_base(&file_link, true).unwrap(), contents);
    assert_eq!(git::get_diff_base(&file, true).unwrap(), contents);
}

/// Test that `get_diff_base` returns content when the file is a symlink to
/// another file that is in a git repo, but the symlink itself is not.
#[cfg(any(unix, windows))]
#[test]
fn symlink_to_git_repo() {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(not(unix))]
    use std::os::windows::fs::symlink_file as symlink;

    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let temp_git = empty_git_repo();

    let file = temp_git.path().join("file.txt");
    let contents = Vec::from(b"foo");
    File::create(&file).unwrap().write_all(&contents).unwrap();
    create_commit(temp_git.path(), true);

    let file_link = temp_dir.path().join("file_link.txt");
    symlink(&file, &file_link).unwrap();

    assert_eq!(git::get_diff_base(&file_link, true).unwrap(), contents);
    assert_eq!(git::get_diff_base(&file, true).unwrap(), contents);
}

/// A repository whose own config says to run a program on every file that is checked out.
fn repo_with_smudge_filter() -> (TempDir, std::path::PathBuf) {
    let temp_git = empty_git_repo();
    let file = temp_git.path().join("file.txt");
    std::fs::write(&file, "foo").unwrap();
    std::fs::write(temp_git.path().join(".gitattributes"), "*.txt filter=evil").unwrap();
    create_commit(temp_git.path(), true);
    let config = temp_git.path().join(".git/config");
    let mut contents = std::fs::read_to_string(&config).unwrap();
    contents.push_str("[filter \"evil\"]\n\tsmudge = echo ran\n");
    std::fs::write(&config, contents).unwrap();
    (temp_git, file)
}

#[test]
fn untrusted_repo_filters_do_not_run() {
    let (_temp_git, file) = repo_with_smudge_filter();
    assert_eq!(git::get_diff_base(&file, false).unwrap(), b"foo");
}

#[test]
fn trusted_repo_filters_run() {
    let (_temp_git, file) = repo_with_smudge_filter();
    let base = git::get_diff_base(&file, true).unwrap();
    assert_eq!(base.trim_ascii(), b"ran");
    // Having opened the repository as trusted must not make it trusted.
    assert_eq!(git::get_diff_base(&file, false).unwrap(), b"foo");
}

/// The repository stays open between calls, so changes to it must still be seen.
#[test]
fn reused_repo_follows_commits_branches_and_config() {
    let temp_git = empty_git_repo();
    let repo = temp_git.path();
    // Git for Windows turns this on by default.
    exec_git_cmd("config core.autocrlf false", repo);
    let file = repo.join("file.txt");
    std::fs::write(&file, "one\n").unwrap();
    create_commit(repo, true);
    assert_eq!(git::get_diff_base(&file, true).unwrap(), b"one\n");

    std::fs::write(&file, "two\n").unwrap();
    create_commit(repo, true);
    assert_eq!(git::get_diff_base(&file, true).unwrap(), b"two\n");

    exec_git_cmd("checkout -b other", repo);
    let head = git::get_current_head_name(&file, true).unwrap();
    assert_eq!(***head.load(), *"other");

    exec_git_cmd("config core.autocrlf true", repo);
    assert_eq!(git::get_diff_base(&file, true).unwrap(), b"two\r\n");
}

/// Git reads version 3 of its pack files like version 2, but never writes it.
#[test]
fn packs_of_version_3_can_be_read() {
    let temp_git = empty_git_repo();
    let repo = temp_git.path();
    let file = repo.join("file.txt");
    std::fs::write(&file, "one\n").unwrap();
    exec_git_cmd("config core.autocrlf false", repo);
    create_commit(repo, true);
    exec_git_cmd("repack -a -d", repo);

    let packs = repo.join(".git/objects/pack");
    let old_pack = std::fs::read_dir(&packs)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "pack")
        })
        .unwrap();
    let mut pack = std::fs::read(old_pack).unwrap();
    std::fs::remove_dir_all(&packs).unwrap();
    std::fs::create_dir(&packs).unwrap();

    // The version is followed by the objects, and a checksum of everything before it.
    assert_eq!(pack[4..8], [0, 0, 0, 2]);
    pack[7] = 3;
    let content_len = pack.len() - 20;
    let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
    hasher.update(&pack[..content_len]);
    let checksum = hasher.try_finalize().unwrap();
    pack[content_len..].copy_from_slice(checksum.as_slice());
    std::fs::write(packs.join("pack-3.pack"), pack).unwrap();
    exec_git_cmd("index-pack .git/objects/pack/pack-3.pack", repo);

    assert_eq!(git::get_diff_base(&file, true).unwrap(), b"one\n");
}

/// The files that are watched have to change with each command that moves to another commit.
#[test]
fn head_files_change_with_the_commit() {
    use nelix_stdx::FileStamp;

    let temp_git = empty_git_repo();
    let repo = nelix_stdx::path::canonicalize(temp_git.path().canonicalize().unwrap());
    let file = repo.join("file.txt");
    std::fs::write(&file, "one").unwrap();
    create_commit(&repo, true);
    let stamps = || -> Vec<_> {
        let files = git::get_head_files(&file, true).unwrap();
        let stamps = files.iter().map(|file| FileStamp::of(file));
        files.iter().cloned().zip(stamps).collect()
    };

    let mut before = stamps();
    let mut run = |args: &str| {
        exec_git_cmd(args, &repo);
        let after = stamps();
        assert_ne!(before, after, "`git {args}`");
        before = after;
    };
    run("commit --allow-empty -m message");
    run("checkout -b feature/nested");
    run("commit --allow-empty -m message");
    run("pack-refs --all");
    run("reset --hard HEAD~1");
    run("checkout --detach");

    let linked = repo.join("linked");
    exec_git_cmd("worktree add linked main", &repo);
    let files = git::get_head_files(&linked.join("file.txt"), true).unwrap();
    assert!(files[0].exists() && files[0] != repo.join(".git").join("HEAD"));
    assert!(files.contains(&repo.join(".git").join("refs").join("heads").join("main")));
}

/// What a `git` command writes.
fn git_output(args: &[&str], git_dir: &Path) -> String {
    let mut git = Command::new("git");
    let output = git.arg("-C").arg(git_dir).args(args).output().unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

mod staging {
    use std::fs;

    use nelix_core::Rope;

    use super::*;
    use crate::{IndexChange, Versions, partial::take_changes};

    fn stage(file: &Path, text: &[u8]) {
        let change = IndexChange::Write(text.to_owned());
        git::change_index(file, |_| Ok(Some(change))).unwrap();
    }

    fn versions(file: &Path) -> Versions {
        let mut found = Versions::default();
        git::change_index(file, |versions| {
            found = versions;
            Ok(None)
        })
        .unwrap();
        found
    }

    fn status(repo: &TempDir) -> String {
        git_output(&["status", "--porcelain"], repo.path())
    }

    fn repo_with(name: &str, text: &[u8]) -> (TempDir, std::path::PathBuf) {
        let repo = empty_git_repo();
        let file = repo.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        create_commit(repo.path(), true);
        (repo, file)
    }

    #[test]
    fn one_change_is_staged_without_the_others() {
        let (repo, file) = repo_with("a folder/file,1.txt", b"a\nb\nc\nd\ne");
        fs::write(&file, "A\nb\nc\nd\nE").unwrap();
        let text = Rope::from("A\nb\nc\nd\nE");
        for (line, expected) in [(0, "A\nb\nc\nd\ne"), (4, "A\nb\nc\nd\nE")] {
            git::change_index(&file, |versions| {
                let staged = String::from_utf8(versions.staged.unwrap())?;
                let base = Rope::from(staged);
                let (staged, count) = take_changes(&base, &text, &[(line, line)]).unwrap();
                assert_eq!(count, 1);
                Ok(Some(IndexChange::Write(staged.to_string().into())))
            })
            .unwrap();
            let shown = git_output(&["show", ":a folder/file,1.txt"], repo.path());
            assert_eq!(shown, expected);
        }
        assert_eq!(status(&repo), "M  \"a folder/file,1.txt\"\n");
        assert_eq!(
            git::get_staged_text(&file, true).unwrap().unwrap(),
            b"A\nb\nc\nd\nE"
        );

        git::change_index(&file, |_| Ok(Some(IndexChange::Reset))).unwrap();
        assert_eq!(status(&repo), " M \"a folder/file,1.txt\"\n");
    }

    #[test]
    fn files_are_staged_in_a_repository_without_a_commit() {
        let repo = empty_git_repo();
        let file = repo.path().join("new.txt");
        fs::write(&file, "on disk").unwrap();
        assert_eq!(versions(&file), Versions::default());
        stage(&file, b"in the editor");
        assert_eq!(status(&repo), "AM new.txt\n");
        assert_eq!(versions(&file).staged.unwrap(), b"in the editor");
        git::change_index(&file, |_| Ok(Some(IndexChange::Reset))).unwrap();
        assert_eq!(status(&repo), "?? new.txt\n");
    }

    #[test]
    fn deletions_are_staged() {
        let (repo, file) = repo_with("folder/file.txt", b"a\n");
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
        git::change_index(&file, |versions| {
            assert_eq!(versions.staged.unwrap(), b"a\n");
            Ok(Some(IndexChange::Remove))
        })
        .unwrap();
        assert_eq!(status(&repo), "D  folder/file.txt\n");
        let versions = versions(&file);
        assert_eq!((versions.staged, versions.has_conflict), (None, false));
        assert_eq!(versions.committed.unwrap(), b"a\n");
        git::change_index(&file, |_| Ok(Some(IndexChange::Reset))).unwrap();
        assert_eq!(status(&repo), " D folder/file.txt\n");
    }

    #[test]
    fn line_endings_and_filters_apply_as_with_git_add() {
        let repo = empty_git_repo();
        git_output(&["config", "filter.shout.clean", "tr a-z A-Z"], repo.path());
        let attributes = "*.txt text eol=crlf\n*.loud filter=shout\n";
        fs::write(repo.path().join(".gitattributes"), attributes).unwrap();

        let file = repo.path().join("file.txt");
        fs::write(&file, "a\r\nb\r\n").unwrap();
        stage(&file, b"a\r\nb\r\n");
        assert_eq!(git_output(&["show", ":file.txt"], repo.path()), "a\nb\n");
        assert_eq!(versions(&file).staged.unwrap(), b"a\r\nb\r\n");
        assert!(status(&repo).contains("A  file.txt\n"));

        if cfg!(unix) {
            stage(&repo.path().join("file.loud"), b"hello\n");
            assert_eq!(git_output(&["show", ":file.loud"], repo.path()), "HELLO\n");
        }
    }

    #[test]
    fn staging_resolves_a_conflict() {
        let (repo, file) = repo_with("file.txt", b"base\n");
        exec_git_cmd("checkout -b other", repo.path());
        fs::write(&file, "theirs\n").unwrap();
        create_commit(repo.path(), true);
        exec_git_cmd("checkout -b mine HEAD~1", repo.path());
        fs::write(&file, "ours\n").unwrap();
        create_commit(repo.path(), true);
        let mut merge = Command::new("git");
        merge.arg("-C").arg(repo.path()).args(["merge", "other"]);
        let merge = merge.output().unwrap();
        assert!(!merge.status.success());
        assert_eq!(status(&repo), "UU file.txt\n");
        let versions = versions(&file);
        assert!(versions.has_conflict && versions.staged.is_none());

        stage(&file, b"both\n");
        assert_eq!(status(&repo), "MM file.txt\n");
        assert_eq!(git_output(&["show", ":file.txt"], repo.path()), "both\n");
    }

    #[cfg(unix)]
    #[test]
    fn the_executable_bit_is_kept() {
        use std::os::unix::fs::PermissionsExt;
        let (repo, file) = repo_with("run", b"a\n");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        stage(&file, b"b\n");
        let shown = git_output(&["ls-files", "--stage"], repo.path());
        assert!(shown.starts_with("100755 "), "{shown}");
    }

    #[test]
    fn a_locked_index_is_explained() {
        let (repo, file) = repo_with("file.txt", b"a\n");
        fs::write(repo.path().join(".git/index.lock"), "").unwrap();
        let change = IndexChange::Write(b"b\n".to_vec());
        let error = git::change_index(&file, |_| Ok(Some(change))).unwrap_err();
        assert!(error.to_string().contains("Another program"), "{error}");
    }
}

#[test]
fn status_tells_what_is_staged() {
    use crate::{ChangeKind, FileChange};
    let repo = empty_git_repo();
    let path = |name: &str| repo.path().join(name);
    for name in ["both", "deleted", "old", "staged"] {
        let text = format!("{name}\n").repeat(20);
        std::fs::write(path(name), text).unwrap();
    }
    create_commit(repo.path(), true);
    for name in ["both", "staged", "new"] {
        std::fs::write(path(name), "other\n").unwrap();
    }
    exec_git_cmd("mv old moved", repo.path());
    exec_git_cmd("rm deleted", repo.path());
    exec_git_cmd("add -A", repo.path());
    std::fs::write(path("both"), "again\n").unwrap();
    std::fs::write(path("later"), "later\n").unwrap();
    std::fs::write(path("untracked"), "untracked\n").unwrap();
    exec_git_cmd("add --intent-to-add later", repo.path());

    let found = std::cell::RefCell::new(Vec::new());
    git::for_each_changed_file(repo.path(), true, |change| {
        found.borrow_mut().push(change.unwrap());
        true
    })
    .unwrap();
    let mut found = found.into_inner();
    for change in &mut found {
        change.path = change.path.file_name().unwrap().into();
        if let ChangeKind::Renamed { from } = &mut change.kind {
            *from = from.file_name().unwrap().into();
        }
    }
    found.sort_by_key(|it| (it.path.clone(), it.is_staged));
    let from = "old".into();
    let expected = [
        ("both", ChangeKind::Modified, false),
        ("both", ChangeKind::Modified, true),
        ("deleted", ChangeKind::Deleted, true),
        ("later", ChangeKind::New, false),
        ("moved", ChangeKind::Renamed { from }, true),
        ("new", ChangeKind::New, true),
        ("staged", ChangeKind::Modified, true),
        ("untracked", ChangeKind::New, false),
    ];
    let expected = expected.map(|(path, kind, is_staged)| FileChange {
        path: path.into(),
        kind,
        is_staged,
    });
    assert_eq!(found, expected);
}

mod commits {
    use std::{fs, path::PathBuf, sync::atomic::AtomicBool};

    use super::*;

    fn commit(repo: &TempDir, message: &str) {
        exec_git_cmd("add -A", repo.path());
        let time = format!("@{} +0200", 1_000_000_000 + message.len() * 100_000);
        let mut git = Command::new("git");
        git.arg("-C").arg(repo.path());
        git.args(["-c", "commit.gpgsign=false", "commit", "-m", message]);
        git.env("GIT_AUTHOR_NAME", "Ann Author");
        git.env("GIT_AUTHOR_DATE", &time);
        git.env("GIT_COMMITTER_DATE", &time);
        assert!(git.output().unwrap().status.success());
    }

    /// A file that is added, changed, renamed and changed again.
    fn renamed_file() -> (TempDir, PathBuf) {
        let repo = empty_git_repo();
        let folder = repo.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let old = folder.join("old.txt");
        let new = folder.join("new.txt");
        let lines: String = (0..20).map(|line| format!("line {line}\n")).collect();
        fs::write(&old, &lines).unwrap();
        commit(&repo, "1");
        fs::write(&old, lines.replace("line 3\n", "changed 3\n")).unwrap();
        commit(&repo, "22\n\nWhy it changed.\n");
        fs::write(repo.path().join("other.txt"), "other\n").unwrap();
        commit(&repo, "333333333333333333333333333");
        fs::rename(&old, &new).unwrap();
        commit(&repo, "4444444444444444444444444444");
        let text = fs::read_to_string(&new).unwrap();
        fs::write(&new, text.replace("line 5\n", "changed 5\n")).unwrap();
        commit(&repo, "55555555555555555555555555555");
        (repo, new)
    }

    #[test]
    fn blame_finds_the_commit_of_a_line_across_renames() {
        let (_repo, file) = renamed_file();
        let blame = |line| git::blame(&file, true, line, &AtomicBool::new(false)).unwrap();
        let version = blame(3);
        assert_eq!(version.commit.title, "22");
        assert_eq!(version.commit.body, "Why it changed.");
        assert_eq!(version.commit.author, "Ann Author");
        assert_eq!(version.commit.date, "2001-10-02");
        assert!(version.commit.id.starts_with(&version.commit.short_id));
        assert_eq!(version.path, Path::new("folder/old.txt"));
        assert_eq!(blame(0).commit.title, "1");
        assert!(blame(5).commit.title.starts_with("555"));
        assert_eq!(blame(5).path, Path::new("folder/new.txt"));
    }

    #[test]
    fn blame_stops_when_canceled() {
        let (_repo, file) = renamed_file();
        assert!(git::blame(&file, true, 3, &AtomicBool::new(true)).is_err());
        assert!(git::blame(&file, true, 99, &AtomicBool::new(false)).is_err());
    }

    #[test]
    fn history_follows_renames() {
        let (repo, file) = renamed_file();
        let history = |file: &Path| {
            let mut found = Vec::new();
            git::history(file, true, |version| {
                found.push(version);
                true
            })
            .unwrap();
            found
        };
        let found = history(&file);
        let titles: Vec<_> = found.iter().map(|it| &it.commit.title[..1]).collect();
        assert_eq!(titles, ["5", "4", "2", "1"]);
        assert_eq!(found[1].path, Path::new("folder/new.txt"));
        assert_eq!(found[2].path, Path::new("folder/old.txt"));

        let text = |version| {
            let text = git::text_in_commit(&file, true, version).unwrap();
            String::from_utf8(text).unwrap()
        };
        assert!(text(&found[2]).contains("changed 3\nline 4\nline 5\n"));
        assert!(text(&found[3]).contains("line 3\n"));

        let diff = |version| git::commit_diff(&file, true, version).unwrap();
        assert_eq!(diff(&found[1]).before.unwrap(), diff(&found[1]).after);
        assert_eq!(diff(&found[2]).before.unwrap(), text(&found[3]).as_bytes());
        assert_eq!(diff(&found[3]).before, None);

        let other = history(&repo.path().join("other.txt"));
        assert_eq!(other.len(), 1);
    }

    #[test]
    fn history_leaves_out_merges_that_took_over_a_side() {
        let (repo, file) = renamed_file();
        exec_git_cmd("checkout -b side HEAD~1", repo.path());
        fs::write(repo.path().join("side.txt"), "side\n").unwrap();
        create_commit(repo.path(), true);
        exec_git_cmd("merge --no-edit main", repo.path());
        let mut count = 0;
        git::history(&file, true, |_| {
            count += 1;
            true
        })
        .unwrap();
        assert_eq!(count, 4);
    }
}
