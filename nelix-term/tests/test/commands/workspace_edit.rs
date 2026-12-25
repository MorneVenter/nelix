use std::path::Path;

use nelix_lsp::{OffsetEncoding, lsp};
use nelix_term::application::Application;
use serde_json::json;

use super::*;

fn apply(app: &mut Application, ops: serde_json::Value) -> bool {
    let edit: lsp::WorkspaceEdit =
        serde_json::from_value(json!({ "documentChanges": ops })).unwrap();
    app.editor
        .apply_workspace_edit(OffsetEncoding::Utf16, &edit)
        .is_ok()
}

fn uri(path: &Path) -> String {
    lsp::Url::from_file_path(path).unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn resource_ops_keep_existing_target() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let from = dir.path().join("from.txt");
    let to = dir.path().join("to.txt");
    std::fs::write(&from, "from")?;
    std::fs::write(&to, "keep")?;
    let mut app = AppBuilder::new().build()?;

    assert!(!apply(
        &mut app,
        json!([{ "kind": "create", "uri": uri(&to) }])
    ));
    assert!(!apply(
        &mut app,
        json!([{ "kind": "rename", "oldUri": uri(&from), "newUri": uri(&to) }])
    ));
    assert!(apply(
        &mut app,
        json!([{ "kind": "create", "uri": uri(&to), "options": { "ignoreIfExists": true } }])
    ));
    assert_eq!(std::fs::read_to_string(&to)?, "keep");
    assert!(from.exists());

    test_key_sequence(&mut app, None, None, false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_a_folder_moves_the_documents_inside_it() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let dir = nelix_stdx::path::canonicalize(dir.path());
    let (from, to) = (dir.join("from"), dir.join("to"));
    std::fs::create_dir_all(from.join("inner"))?;
    std::fs::write(from.join("inner/file.txt"), "text")?;
    // Its name starts with the folder's, but it isn't inside.
    std::fs::write(dir.join("from.txt"), "text")?;
    let mut app = AppBuilder::new()
        .with_file(from.join("inner/file.txt"), None)
        .with_file(dir.join("from.txt"), None)
        .build()?;

    assert!(apply(
        &mut app,
        json!([{ "kind": "rename", "oldUri": uri(&from), "newUri": uri(&to) }])
    ));
    test_key_sequence(
        &mut app,
        Some("inew <esc>:wa<ret>"),
        Some(&|app| {
            assert!(
                app.editor
                    .document_by_path(to.join("inner/file.txt"))
                    .is_some()
            );
            assert!(app.editor.document_by_path(dir.join("from.txt")).is_some());
            assert!(!from.exists(), "saving must not bring the old folder back");
        }),
        false,
    )
    .await
}

fn insert(path: &Path, version: Option<i32>, text: &str) -> serde_json::Value {
    let start = json!({ "line": 0, "character": 0 });
    json!({
        "textDocument": { "uri": uri(path), "version": version },
        "edits": [{ "range": { "start": start, "end": start }, "newText": text }],
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_changes_if_one_part_fails() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let dir = nelix_stdx::path::canonicalize(dir.path());
    let [open, closed, new] = ["open.txt", "closed.txt", "new.txt"].map(|name| dir.join(name));
    let folder = dir.join("folder");
    std::fs::write(&open, "open")?;
    std::fs::write(&closed, "closed")?;
    std::fs::create_dir(&folder)?;
    std::fs::write(folder.join("file"), "")?;
    let mut app = AppBuilder::new().with_file(&open, None).build()?;

    let create = |path: &Path| json!({ "kind": "create", "uri": uri(path) });
    let delete = |path: &Path| json!({ "kind": "delete", "uri": uri(path) });
    let failing = [
        // Not a file, an outdated version, and an URI that isn't a path.
        json!([
            insert(&open, None, "x"),
            insert(&closed, None, "x"),
            insert(&folder, None, "x")
        ]),
        json!([insert(&closed, None, "x"), insert(&open, Some(7), "x")]),
        json!([insert(&open, Some(0), "x"), insert(&open, Some(0), "x")]),
        json!([insert(&open, None, "x"), create(&new), create(&closed)]),
        json!([create(&new), insert(&new, None, "x"), create(&new)]),
        json!([create(&new), delete(&dir.join("missing"))]),
        json!([insert(&open, None, "x"), delete(&closed), delete(&folder)]),
        json!([
            create(&new),
            { "kind": "rename", "oldUri": uri(&open), "newUri": uri(&closed) },
        ]),
    ];
    for edit in failing {
        assert!(!apply(&mut app, edit.clone()), "{edit}");
        let doc = app.editor.document_by_path(&open).unwrap();
        assert_eq!(
            (doc.text().to_string().as_str(), doc.version()),
            ("open", 0)
        );
        assert_eq!(app.editor.documents().count(), 1, "{edit}");
        assert!(closed.exists() && !new.exists(), "{edit}");
    }
    test_key_sequence(&mut app, None, None, false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn steps_can_build_on_earlier_ones() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let dir = nelix_stdx::path::canonicalize(dir.path());
    let [from, to, new] = ["from.txt", "to.txt", "new.txt"].map(|name| dir.join(name));
    std::fs::write(&from, "text")?;
    let mut app = AppBuilder::new().with_file(&from, None).build()?;

    assert!(apply(
        &mut app,
        json!([
            insert(&from, Some(0), "a "),
            insert(&from, Some(1), "b "),
            { "kind": "rename", "oldUri": uri(&from), "newUri": uri(&to) },
            insert(&to, None, "c "),
            { "kind": "create", "uri": uri(&from) },
            { "kind": "create", "uri": uri(&new) },
            insert(&new, None, "new"),
            { "kind": "delete", "uri": uri(&from) },
        ])
    ));
    let text = |path: &Path| {
        app.editor
            .document_by_path(path)
            .unwrap()
            .text()
            .to_string()
    };
    assert_eq!(text(&to), "c b a text");
    assert!(text(&new).starts_with("new"));
    assert!(!from.exists());
    test_key_sequence(&mut app, None, None, false).await
}
