use super::*;

use nelix_stdx::path;

#[tokio::test(flavor = "multi_thread")]
async fn test_split_write_quit_all() -> anyhow::Result<()> {
    let mut file1 = tempfile::NamedTempFile::new()?;
    let mut file2 = tempfile::NamedTempFile::new()?;
    let mut file3 = tempfile::NamedTempFile::new()?;

    let mut app = helpers::AppBuilder::new()
        .with_file(file1.path(), None)
        .build()?;

    test_key_sequences(
        &mut app,
        vec![
            (
                Some(&format!(
                    "ihello1<esc>:sp<ret>:o {}<ret>ihello2<esc>:sp<ret>:o {}<ret>ihello3<esc>",
                    file2.path().to_string_lossy(),
                    file3.path().to_string_lossy()
                )),
                Some(&|app| {
                    let docs: Vec<_> = app.editor.documents().collect();
                    assert_eq!(3, docs.len());

                    let doc1 = docs
                        .iter()
                        .find(|doc| doc.path().unwrap() == path::normalize(file1.path()))
                        .unwrap();

                    assert_eq!("hello1", doc1.text().to_string());

                    let doc2 = docs
                        .iter()
                        .find(|doc| doc.path().unwrap() == path::normalize(file2.path()))
                        .unwrap();

                    assert_eq!("hello2", doc2.text().to_string());

                    let doc3 = docs
                        .iter()
                        .find(|doc| doc.path().unwrap() == path::normalize(file3.path()))
                        .unwrap();

                    assert_eq!("hello3", doc3.text().to_string());

                    helpers::assert_status_not_error(&app.editor);
                    assert_eq!(3, app.editor.tree.views().count());
                }),
            ),
            (
                Some(":wqa<ret>"),
                Some(&|app| {
                    helpers::assert_status_not_error(&app.editor);
                    assert_eq!(0, app.editor.tree.views().count());
                }),
            ),
        ],
        true,
    )
    .await?;

    helpers::assert_file_has_content(&mut file1, &LineFeedHandling::Native.apply("hello1"))?;
    helpers::assert_file_has_content(&mut file2, &LineFeedHandling::Native.apply("hello2"))?;
    helpers::assert_file_has_content(&mut file3, &LineFeedHandling::Native.apply("hello3"))?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn test_split_write_quit_same_file() -> anyhow::Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    let mut app = helpers::AppBuilder::new()
        .with_file(file.path(), None)
        .build()?;

    test_key_sequences(
        &mut app,
        vec![
            (
                Some("O<esc>ihello<esc>:sp<ret>ogoodbye<esc>"),
                Some(&|app| {
                    assert_eq!(2, app.editor.tree.views().count());
                    helpers::assert_status_not_error(&app.editor);

                    let mut docs: Vec<_> = app.editor.documents().collect();
                    assert_eq!(1, docs.len());

                    let doc = docs.pop().unwrap();

                    assert_eq!(
                        LineFeedHandling::Native.apply("hello\ngoodbye"),
                        doc.text().to_string()
                    );

                    assert!(doc.is_modified());
                }),
            ),
            (
                Some(":wq<ret>"),
                Some(&|app| {
                    helpers::assert_status_not_error(&app.editor);
                    assert_eq!(1, app.editor.tree.views().count());

                    let mut docs: Vec<_> = app.editor.documents().collect();
                    assert_eq!(1, docs.len());

                    let doc = docs.pop().unwrap();

                    assert_eq!(
                        LineFeedHandling::Native.apply("hello\ngoodbye"),
                        doc.text().to_string()
                    );

                    assert!(!doc.is_modified());
                }),
            ),
        ],
        false,
    )
    .await?;

    helpers::assert_file_has_content(&mut file, &LineFeedHandling::Native.apply("hello\ngoodbye"))?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn test_changes_in_splits_apply_to_all_views() -> anyhow::Result<()> {
    // Transactions must be applied to any view that has the changed document open.
    // This sequence would panic since the jumplist entry would be modified in one
    // window but not the other. Attempting to update the changelist in the other
    // window would cause a panic since it would point outside of the document.

    // The key sequence here:
    // * <C-w>v       Create a vertical split of the current buffer.
    //                Both views look at the same doc.
    // * [<space>     Add a line ending to the beginning of the document.
    //                The cursor is now at line 2 in window 2.
    // * <C-s>        Save that selection to the jumplist in window 2.
    // * <C-w>w       Switch to window 1.
    // * kd           Delete line 1 in window 1.
    // * <C-w>q       Close window 1, focusing window 2.
    // * d            Delete line 1 in window 2.
    //
    // This panicked in the past because the jumplist entry on line 2 of window 2
    // was not updated and after the `kd` step, pointed outside of the document.
    test((
        "#[|]#",
        "<C-w>v[<space><C-s><C-w>wkd<C-w>qd",
        "#[|]#",
        LineFeedHandling::AsIs,
    ))
    .await?;

    // Transactions are applied to the views for windows lazily when they are focused.
    // This case panics if the transactions and inversions are not applied in the
    // correct order as we switch between windows.
    test((
        "#[|]#",
        "[<space>[<space>[<space><C-w>vuuu<C-w>wUUU<C-w>quuu",
        "#[|]#",
        LineFeedHandling::AsIs,
    ))
    .await?;

    // This sequence undoes part of the history and then adds new changes, creating a
    // new branch in the history tree. Mapping a jump to the current revision applies transactions down
    // and up to the lowest common ancestor in the path between old and new revision
    // numbers. If we apply these up/down transactions in the wrong order, this case
    // panics.
    // The key sequence:
    // * 3[<space>    Create three empty lines so we are at the end of the document.
    // * <C-w>v<C-s>  Create a split and save that point at the end of the document
    //                in the jumplist.
    // * <C-w>w       Switch back to the first window.
    // * uu           Undo twice (not three times which would bring us back to the
    //                root of the tree).
    // * 3[<space>    Create three empty lines. Now the end of the document is past
    //                where it was on step 1.
    // * <C-w>q       Close window 1, focusing window 2 and causing a sync. This step
    //                panics if we don't apply in the right order.
    // * %d           Clean up the buffer.
    test((
        "#[|]#",
        "3[<space><C-w>v<C-s><C-w>wuu3[<space><C-w>q%d",
        "#[|]#",
        LineFeedHandling::AsIs,
    ))
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn test_changes_in_splits_jumplist_sync() -> anyhow::Result<()> {
    // When jumping backwards (<C-o>) switches between two documents, we need to
    // ensure that the current view has been synced with all changes to the
    // document that occurred since the last time the view focused this document.
    // If the view isn't synced then this case panics since we try to form a
    // selection on "test" (which was deleted in the other view).
    test((
        "#[test|]#",
        "<C-w>sgf<C-w>wd<C-w>w<C-o><C-w>qd",
        "#[|]#",
        LineFeedHandling::AsIs,
    ))
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn test_reload_all_with_split_jumplist() -> anyhow::Result<()> {
    // Jumps in the second split have to be mapped through the reload.
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(b"line1\nline2\nline3\n")?;
    file.flush()?;

    let mut app = helpers::AppBuilder::new()
        .with_file(file.path(), None)
        .build()?;

    test_key_sequence(
        &mut app,
        Some("<C-w>s]<space>%2Gms/:rla<ret>%J<C-w>q"),
        Some(&|app| {
            helpers::assert_status_not_error(&app.editor);
        }),
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn test_reload_all_keeps_unsaved_changes() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    // The paths of documents are canonical, and on Windows this one may not be.
    let path = path::canonicalize(dir.path());
    let (clean, modified) = (path.join("clean.txt"), path.join("modified.txt"));
    std::fs::write(&clean, "old\n")?;
    std::fs::write(&modified, "old\n")?;
    let mut app = helpers::AppBuilder::new()
        .with_file(&clean, None)
        .with_file(&modified, None)
        .build()?;

    let text = |app: &nelix_term::application::Application, path: &std::path::Path| {
        let doc = app.editor.document_by_path(path).unwrap();
        doc.text().to_string()
    };
    let edit = format!(":o {}<ret>iunsaved <esc>", modified.display());
    test_key_sequences(
        &mut app,
        vec![
            (
                Some(edit.as_str()),
                Some(&|_| {
                    std::fs::write(&clean, "new\n").unwrap();
                    std::fs::write(&modified, "new\n").unwrap();
                }),
            ),
            (
                Some(":reload-all<ret>"),
                Some(&|app| {
                    assert_eq!(text(app, &clean), "new\n");
                    assert_eq!(text(app, &modified), "unsaved old\n");
                    let (message, severity) = app.editor.get_status().unwrap();
                    assert_eq!(*severity, nelix_core::diagnostic::Severity::Error);
                    assert!(message.contains("modified.txt"), "{message}");
                }),
            ),
            (
                Some(":reload<ret>"),
                Some(&|app| assert_eq!(text(app, &modified), "new\n")),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn clicks_and_the_cursor_allow_for_a_sidebar() -> anyhow::Result<()> {
    let mut config = helpers::test_config();
    config.editor.bufferline = nelix_view::editor::BufferLine::Always;
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_input_text("#[o|]#ne\ntwo\nthree\n")
        .build()?;
    app.editor.set_sidebar(nelix_view::tree::Side::Left, 30);
    for key in nelix_view::input::parse_macro("<C-w>v")? {
        app.handle_terminal_events(Ok(helpers::key(key))).await;
    }

    let sidebar = app.editor.tree.sidebar_area().unwrap();
    assert_eq!((sidebar.x, sidebar.y, sidebar.width), (0, 1, 30));
    let views: Vec<_> = app.editor.tree.traverse().map(|(id, _)| id).collect();
    assert_eq!(app.editor.tree.get(views[0]).area.x, 30);

    // Click on the "r" of "three" in each split.
    for &id in &views {
        let (column, row) = {
            let view = app.editor.tree.get(id);
            let inner = view.inner_area(app.editor.document(view.doc).unwrap());
            (inner.x + 2, inner.y + 2)
        };
        app.handle_terminal_events(Ok(helpers::click(column, row)))
            .await;

        assert_eq!(app.editor.tree.focus, id);
        let doc = nelix_view::doc!(app.editor);
        assert_eq!(doc.selection(id), &Selection::single(10, 11));
        let cursor = app.editor.cursor().0.unwrap();
        assert_eq!((cursor.col, cursor.row), (column.into(), row.into()));
    }

    // Clicks on the sidebar don't reach the splits.
    app.handle_terminal_events(Ok(helpers::click(29, 1))).await;
    assert_eq!(app.editor.tree.focus, views[1]);
    assert_eq!(
        nelix_view::doc!(app.editor).selection(views[1]),
        &Selection::single(10, 11)
    );

    test_key_sequence(&mut app, None, None, false).await
}

fn widths(app: &nelix_term::application::Application) -> Vec<u16> {
    let tree = &app.editor.tree;
    tree.traverse().map(|(_, view)| view.area.width).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn splits_are_resized_by_keys() -> anyhow::Result<()> {
    // The screen is 120 columns wide, and one is between the splits.
    let mut app = AppBuilder::new().build()?;
    let has = |expected: [u16; 2]| move |app: &_| assert_eq!(widths(app), expected);
    let height =
        |app: &nelix_term::application::Application| nelix_view::view!(app.editor).area.height;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("<C-w>v"),
                Some(&|app| assert!(widths(app)[0].abs_diff(widths(app)[1]) <= 1)),
            ),
            (
                Some("10<C-w><gt>"),
                Some(&|app| assert!((widths(app)[1] - widths(app)[0]).abs_diff(20) <= 1)),
            ),
            (Some("99<C-w><gt>"), Some(&has([10, 109]))),
            (Some("99<C-w><lt>"), Some(&has([109, 10]))),
            (
                Some("<C-w>="),
                Some(&|app| assert!(widths(app)[0].abs_diff(widths(app)[1]) <= 1)),
            ),
            (
                Some("<C-w>s99<C-w>-"),
                Some(&|app| assert_eq!(height(app), 3)),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn splits_are_resized_by_dragging_the_border() -> anyhow::Result<()> {
    let mut app = AppBuilder::new().build()?;
    for key in nelix_view::input::parse_macro("<C-w>v")? {
        app.handle_terminal_events(Ok(helpers::key(key))).await;
    }
    let left = widths(&app)[0];
    for (kind, column) in [
        (MouseEventKind::Down(MouseButton::Left), left),
        (MouseEventKind::Drag(MouseButton::Left), left - 15),
        (MouseEventKind::Up(MouseButton::Left), left - 15),
        // It has let go.
        (MouseEventKind::Drag(MouseButton::Left), left - 30),
    ] {
        let event = helpers::mouse(kind, column, 5);
        app.handle_terminal_events(Ok(event)).await;
    }
    assert_eq!(widths(&app)[0], left - 15);
    test_key_sequences(&mut app, vec![(None, None)], false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_click_in_the_buffer_line_switches_to_the_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut config = helpers::test_config();
    config.editor.bufferline = nelix_view::editor::BufferLine::Always;
    let name = |index: usize| format!("a-rather-long-name-{index:02}.txt");
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_file(dir.path().join(name(0)), None)
        .build()?;
    let keys: String = (1..20)
        .map(|index| format!(":o {}<ret>", dir.path().join(name(index)).display()))
        .collect();
    for key in nelix_view::input::parse_macro(&keys)? {
        app.handle_terminal_events(Ok(helpers::key(key))).await;
    }
    run_event_loop_until_idle(&mut app).await;

    let line = |app: &nelix_term::application::Application| {
        let cells = (0..120).map(|column| app.screen().get(column, 0).unwrap().symbol.as_str());
        cells.collect::<String>()
    };
    let current = |app: &nelix_term::application::Application| {
        let path = nelix_view::doc!(app.editor).path().unwrap();
        path.file_name().unwrap().to_str().unwrap().to_owned()
    };
    // There isn't room for all of them, but the current one is there.
    assert!(line(&app).contains(&name(19)), "{}", line(&app));
    assert!(!line(&app).contains(&name(0)));
    assert_eq!(current(&app), name(19));

    let shown = line(&app);
    let column = shown[..shown.find(&name(18)).unwrap()].chars().count();
    let event = helpers::click(column as u16 + 2, 0);
    app.handle_terminal_events(Ok(event)).await;
    assert_eq!(current(&app), name(18));
    test_key_sequences(&mut app, vec![(None, None)], false).await
}
