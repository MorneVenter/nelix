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
