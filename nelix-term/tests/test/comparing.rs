//! The side-by-side diff.

use std::fs;

use nelix_view::doc;

use super::{
    git::{Repo, repository},
    *,
};

/// The rows of both sides, without gutters and blanks around the text.
fn sides(repo: &Repo) -> [Vec<String>; 2] {
    let editor = &repo.app.editor;
    let screen = repo.app.screen();
    let views: Vec<_> = editor.tree.traverse().map(|(_, view)| view).collect();
    let [left, right] = views[..] else {
        panic!("there are {} views", views.len());
    };
    [left, right].map(|view| {
        let area = view.inner_area(editor.document(view.doc).unwrap());
        let rows = (area.top()..area.bottom()).map(|row| {
            let cells = (area.left()..area.right()).map(|column| screen.get(column, row).unwrap());
            let line: String = cells.map(|cell| cell.symbol.as_str()).collect();
            match line.starts_with("╱╱") {
                true => "╱".to_owned(),
                false => line.trim_end().to_owned(),
            }
        });
        rows.collect()
    })
}

/// Checks the first rows of both sides.
fn assert_sides(repo: &Repo, expected: &[(&str, &str)]) {
    let [left, right] = sides(repo);
    let rows = left.iter().zip(&right).map(|(a, b)| (&a[..], &b[..]));
    let rows: Vec<_> = rows.take(expected.len()).collect();
    assert_eq!(rows, expected);
}

fn numbered(lines: impl Iterator<Item = usize>) -> String {
    lines.map(|line| format!("line {line}\n")).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_line_up_while_editing() -> anyhow::Result<()> {
    let (root, dir) = repository("a\nb\nc\nd\ne\n")?;
    fs::write(root.join("file.txt"), "new\na\nB\nd\ne\n")?;
    let mut repo = Repo::open_in(root, dir, "file.txt")?;
    repo.press("<space>gd").await?;
    let expected = [
        ("╱", "new"),
        ("a", "a"),
        ("b", "B"),
        ("c", "╱"),
        ("d", "d"),
        ("e", "e"),
    ];
    repo.wait_for(|it| it.screen().contains("(last commit)"))
        .await;
    assert_sides(&repo, &expected);

    // The right side is the file.
    repo.press("geoone<ret>two<esc>").await?;
    repo.wait_for(|it| it.screen().contains("two")).await;
    assert_eq!(repo.text(), "new\na\nB\nd\ne\none\ntwo\n");
    let mut longer = expected.to_vec();
    longer.extend([("╱", "one"), ("╱", "two")]);
    assert_sides(&repo, &longer);

    // Keys for changes work in it.
    repo.press("gg]g<space>gu").await?;
    assert_eq!(repo.text(), "new\na\nb\nc\nd\ne\none\ntwo\n");
    repo.press("<space>gS").await?;
    repo.wait_for_message("Staged").await;

    // The same key ends it.
    repo.press("<space>gd").await?;
    assert_eq!(repo.app.editor.tree.views().count(), 1);
    assert_eq!(repo.app.editor.documents().count(), 1);
    assert!(!repo.screen().contains('╱'));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_old_side_cannot_be_edited() -> anyhow::Result<()> {
    let mut repo = Repo::open("a\nb\n").await?;
    repo.press("rA<space>gd<C-w>h").await?;
    assert_eq!(repo.text(), "a\nb\n");
    repo.press("d").await?;
    repo.wait_for_message("can't be edited").await;
    assert_eq!(repo.text(), "a\nb\n");
    repo.press("ixyz<esc>").await?;
    assert_eq!(repo.text(), "a\nb\n");
    repo.press("<space>gu").await?;
    repo.wait_for_message("can't be edited").await;

    // Closing either side ends it, and leaves the file.
    repo.press("<C-w>l:q<ret>").await?;
    assert_eq!(repo.app.editor.tree.views().count(), 1);
    assert_eq!(repo.text(), "A\nb\n");
    repo.press("<space>gd<C-w>h:q<ret>").await?;
    assert_eq!(repo.app.editor.tree.views().count(), 1);
    assert_eq!(repo.text(), "A\nb\n");
    assert_eq!(repo.app.editor.documents().count(), 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn unchanged_lines_fold_and_both_sides_scroll() -> anyhow::Result<()> {
    let (root, dir) = repository(&numbered(1..200))?;
    let changed = numbered((1..100).chain(105..150)) + "new\n" + &numbered(150..200);
    fs::write(root.join("file.txt"), changed)?;
    let mut repo = Repo::open_in(root, dir, "file.txt")?;
    repo.press("<space>gd").await?;
    let expected = [
        ("line 1  … 95 lines", "line 1  … 95 lines"),
        ("line 97", "line 97"),
        ("line 98", "line 98"),
        ("line 99", "line 99"),
        ("line 100", "╱"),
        ("line 101", "╱"),
        ("line 102", "╱"),
        ("line 103", "╱"),
        ("line 104", "╱"),
        ("line 105", "line 105"),
        ("line 106", "line 106"),
        ("line 107", "line 107"),
        ("line 108  … 38 lines", "line 108  … 38 lines"),
        ("line 147", "line 147"),
    ];
    assert_sides(&repo, &expected);

    // A fold opens on both sides.
    repo.press("ggzf").await?;
    let [left, right] = sides(&repo);
    assert_eq!(left[..20], right[..20]);
    assert_eq!(left[1], "line 2");

    // Rows stay next to each other wherever the view is.
    for keys in [
        "<C-d>", "<C-f>", "zz", "<C-w>h", "<C-f>", "<C-d>", "ge", "<C-u>", "gg",
    ] {
        repo.press(keys).await?;
        let [left, right] = sides(&repo);
        let mut same = 0;
        for (left, right) in left.iter().zip(&right) {
            if left.starts_with("line") && right.starts_with("line") {
                assert_eq!(left, right, "after {keys}:\n{}", repo.screen());
                same += 1;
            }
        }
        assert!(same >= 3, "after {keys}:\n{}", repo.screen());
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn wrapped_lines_line_up() -> anyhow::Result<()> {
    let long = "word ".repeat(30);
    let (root, dir) = repository(&format!("a\nshort\nb\n{long}\nc\n"))?;
    fs::write(root.join("file.txt"), format!("a\n{long}\nb\n{long}\nc\n"))?;
    let mut config = helpers::test_config();
    config.editor.soft_wrap.enable = true;
    let mut repo = Repo::open_with(config, root, dir, "file.txt")?;
    repo.press("<space>gd").await?;
    let [left, right] = sides(&repo);
    let row = |side: &[String], text| side.iter().position(|row| row == text).unwrap();
    assert_eq!(left[2], "╱", "{}", repo.screen());
    assert_eq!(row(&left, "b"), row(&right, "b"));
    assert_eq!(row(&left, "c"), row(&right, "c"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_narrow_terminal_shows_one_column() -> anyhow::Result<()> {
    let mut repo = Repo::open("a\nb\n").await?;
    repo.press("rA<C-w>v<space>gd").await?;
    let text = repo.text();
    assert!(text.ends_with("@@ -1,2 +1,2 @@\n-a\n+A\n b\n"), "{text}");
    assert_eq!(doc!(repo.app.editor).language_name(), Some("diff"));
    repo.press("<C-o>").await?;
    assert_eq!(repo.text(), "A\nb\n");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn older_commits_are_compared() -> anyhow::Result<()> {
    let (root, dir) = repository("one\n")?;
    helpers::git(&root, &["mv", "file.txt", "new.txt"]);
    helpers::git(&root, &["commit", "--quiet", "-m", "Rename it"]);
    fs::write(root.join("new.txt"), "one\ntwo\n")?;
    helpers::git(&root, &["commit", "--quiet", "-a", "-m", "Add two"]);
    let mut repo = Repo::open_in(root, dir, "new.txt")?;
    repo.press("<space>gd").await?;
    repo.wait_for_message("is the same as").await;

    repo.press("<space>gh").await?;
    repo.wait_for(|it| {
        let screen = it.screen();
        screen.contains("Add two") && screen.contains("First commit")
    })
    .await;
    repo.press("First<ret>").await?;
    repo.wait_for(|it| it.app.editor.comparison.is_some()).await;
    assert_sides(&repo, &[("one", "one"), ("╱", "two")]);
    assert_eq!(repo.text(), "one\ntwo\n");

    // The commit of a line shows what it changed.
    repo.press("<space>gd<space>gb").await?;
    repo.wait_for(|it| it.screen().contains("Add two")).await;
    repo.press("<ret>").await?;
    repo.wait_for(|it| it.screen().contains("(before")).await;
    assert_sides(&repo, &[("one", "one"), ("╱", "two")]);
    assert!(doc!(repo.app.editor).is_fixed());
    repo.press("<space>gd").await?;
    assert_eq!(repo.app.editor.tree.views().count(), 1);
    assert!(doc!(repo.app.editor).path().is_some());
    Ok(())
}
