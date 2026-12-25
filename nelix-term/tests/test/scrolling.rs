use std::fmt::Write;

use nelix_core::diagnostic::{self, Diagnostic, DiagnosticProvider, LanguageServerId, Severity};
use nelix_term::application::Application;
use nelix_view::current_ref;

use super::*;

/// Lines that hold their own zero based number.
fn numbered_lines(count: usize) -> String {
    let mut text = String::new();
    for line in 0..count {
        writeln!(text, "{line}").unwrap();
    }
    text
}

fn app_with_text(text: &str) -> anyhow::Result<(tempfile::NamedTempFile, Application)> {
    let file = helpers::temp_file_with_contents(text)?;
    let app = AppBuilder::new().with_file(file.path(), None).build()?;
    Ok((file, app))
}

/// The first line on the screen, the line of the cursor and the height of the focused view.
fn position(app: &Application) -> (usize, usize, usize) {
    let (view, doc) = current_ref!(app.editor);
    let text = doc.text().slice(..);
    let cursor = doc.selection(view.id).primary().cursor(text);
    let top = text.char_to_line(doc.view_offset(view.id).anchor);
    (top, text.char_to_line(cursor), view.inner_height())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_view_follows_the_cursor() -> anyhow::Result<()> {
    let (_file, mut app) = app_with_text(&numbered_lines(500))?;
    let scrolloff = app.editor.config().scrolloff;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("300j"),
                Some(&|app| {
                    let (top, cursor, height) = position(app);
                    assert_eq!(cursor, 300);
                    assert_eq!(top, cursor + scrolloff + 1 - height);
                }),
            ),
            (
                Some("250k"),
                Some(&|app| {
                    let (top, cursor, _) = position(app);
                    assert_eq!((top, cursor), (50 - scrolloff, 50));
                }),
            ),
            (
                Some("gg"),
                Some(&|app| assert_eq!(position(app).0, 0, "nothing is above the first line")),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn half_pages_go_there_and_back() -> anyhow::Result<()> {
    let (_file, mut app) = app_with_text(&numbered_lines(500))?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("10j<C-d><C-d>"),
                Some(&|app| {
                    let (top, cursor, height) = position(app);
                    assert_eq!((top, cursor), (height / 2 * 2, 10 + height / 2 * 2));
                }),
            ),
            (
                Some("<C-u><C-u>"),
                Some(&|app| {
                    let (top, cursor, _) = position(app);
                    assert_eq!((top, cursor), (0, 10));
                }),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn aligning_the_view_keeps_the_cursor() -> anyhow::Result<()> {
    let (_file, mut app) = app_with_text(&numbered_lines(500))?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("250jzz"),
                Some(&|app| {
                    let (top, cursor, height) = position(app);
                    assert_eq!(cursor, 250);
                    assert_eq!(top, cursor - (height - 1) / 2);
                }),
            ),
            (
                Some("zt"),
                Some(&|app| {
                    let (top, cursor, _) = position(app);
                    assert_eq!(cursor, 250);
                    assert!((240..=250).contains(&top), "{top}");
                }),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn long_lines_scroll_sideways() -> anyhow::Result<()> {
    let (_file, mut app) = app_with_text(&"0123456789".repeat(100))?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("gl"),
                Some(&|app| {
                    let (view, doc) = current_ref!(app.editor);
                    let offset = doc.view_offset(view.id).horizontal_offset;
                    let width = view.inner_width(doc) as usize;
                    assert!(offset <= 999 && 999 < offset + width, "{offset} {width}");
                }),
            ),
            (
                Some("gh"),
                Some(&|app| {
                    let (view, doc) = current_ref!(app.editor);
                    assert_eq!(doc.view_offset(view.id).horizontal_offset, 0);
                }),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn soft_wrap_moves_by_the_lines_on_screen() -> anyhow::Result<()> {
    let text = format!("{}\nlast\n", "word ".repeat(100).trim_end());
    let (_file, mut app) = app_with_text(&text)?;
    let cursor = |app: &Application| {
        let (view, doc) = current_ref!(app.editor);
        let text = doc.text().slice(..);
        doc.selection(view.id).primary().cursor(text)
    };
    test_key_sequences(
        &mut app,
        vec![
            (Some(":set-option soft-wrap.enable true<ret>"), None),
            (
                Some("j"),
                Some(&|app| {
                    let (view, doc) = current_ref!(app.editor);
                    assert_eq!(position(app).1, 0, "still in the wrapped line");
                    let width = view.inner_width(doc) as usize;
                    let cursor = cursor(app);
                    assert!((width / 2..=width).contains(&cursor), "{cursor} {width}");
                    assert_eq!(cursor % 5, 0, "lines wrap between words");
                }),
            ),
            (
                Some("10j"),
                Some(&|app| assert!(position(app).1 > 0, "past the wrapped line")),
            ),
            (Some("gg"), Some(&|app| assert_eq!(cursor(app), 0))),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_in_one_split_does_not_scroll_the_other() -> anyhow::Result<()> {
    let (_file, mut app) = app_with_text(&numbered_lines(500))?;
    // The second split stays at line 300 while the first adds lines above it.
    test_key_sequence(
        &mut app,
        Some("300jzz<C-w>vgg3Onew<esc><C-w>w"),
        Some(&|app| {
            let (view, doc) = current_ref!(app.editor);
            let (top, cursor, height) = position(app);
            assert_eq!(cursor, 303);
            assert_eq!(top, cursor - (height - 1) / 2);
            assert_eq!(doc.text().line(cursor), "300\n");
            assert_eq!(app.editor.tree.views().count(), 2);
            assert_eq!(view.doc, doc.id());
        }),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn reloading_keeps_the_cursor_on_its_text() -> anyhow::Result<()> {
    let (file, mut app) = app_with_text(&numbered_lines(500))?;
    let changed = format!("added\nabove\n{}", numbered_lines(500));
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("300j"),
                Some(&|_| std::fs::write(file.path(), &changed).unwrap()),
            ),
            (
                Some(":reload<ret>"),
                Some(&|app| {
                    let (_, cursor, _) = position(app);
                    assert_eq!(cursor, 302);
                }),
            ),
        ],
        false,
    )
    .await
}

/// Shows a diagnostic below each of these lines.
pub(super) fn add_diagnostics(app: &mut Application, lines: impl Iterator<Item = usize>) {
    let provider = DiagnosticProvider::Lsp {
        server_id: LanguageServerId::default(),
        identifier: None,
    };
    let id = current_ref!(app.editor).1.id();
    let doc = app.editor.document_mut(id).unwrap();
    let diagnostics = lines.map(|line| {
        let start = doc.text().line_to_char(line);
        Diagnostic {
            range: diagnostic::Range {
                start,
                end: start + 1,
            },
            ends_at_word: false,
            starts_at_word: false,
            zero_width: false,
            line,
            message: "message".to_owned(),
            severity: Some(Severity::Error),
            code: None,
            provider: provider.clone(),
            tags: Vec::new(),
            source: None,
            data: None,
        }
    });
    let diagnostics: Vec<_> = diagnostics.collect();
    doc.replace_diagnostics(diagnostics, &[], None);
}

/// The row of the cursor on the screen.
fn cursor_row(app: &Application) -> usize {
    let (view, doc) = current_ref!(app.editor);
    let text = doc.text().slice(..);
    let cursor = doc.selection(view.id).primary().cursor(text);
    view.screen_coords_at_pos(doc, text, cursor).unwrap().row
}

#[tokio::test(flavor = "multi_thread")]
async fn half_pages_count_the_rows_of_diagnostics() -> anyhow::Result<()> {
    let config: Config = {
        let mut config = test_config();
        config.editor.inline_diagnostics = toml::from_str(r#"other-lines = "hint""#)?;
        config
    };
    let file = helpers::temp_file_with_contents(numbered_lines(500))?;
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_file(file.path(), None)
        .build()?;
    // Each of these takes two rows, so that the cursor can stay in the same one.
    add_diagnostics(&mut app, 0..500);
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("20j<C-d>"),
                Some(&|app| {
                    let (top, cursor, height) = position(app);
                    let (view, doc) = current_ref!(app.editor);
                    let moved = (cursor - 20) * 2;
                    assert!((height / 2..=height / 2 + 1).contains(&moved), "{moved}");
                    // The top row can be a diagnostic, below the first line.
                    let hidden = doc.view_offset(view.id).vertical_offset;
                    assert_eq!(cursor_row(app), (cursor - top) * 2 - hidden);
                }),
            ),
            (
                Some("<C-u>"),
                Some(&|app| {
                    let (_, cursor, _) = position(app);
                    assert!((19..=20).contains(&cursor), "{cursor}");
                }),
            ),
        ],
        false,
    )
    .await
}

/// By default only the line of the cursor shows its diagnostics, and they move away with it.
#[tokio::test(flavor = "multi_thread")]
async fn half_pages_ignore_the_diagnostics_of_the_cursor_line() -> anyhow::Result<()> {
    let (_file, mut app) = app_with_text(&numbered_lines(500))?;
    add_diagnostics(&mut app, 0..500);
    test_key_sequences(
        &mut app,
        vec![
            (Some("10j"), None),
            (
                Some("<C-d>"),
                Some(&|app| {
                    let (top, cursor, height) = position(app);
                    assert_eq!((top, cursor), (height / 2, 10 + height / 2));
                    assert_eq!(cursor_row(app), 10);
                }),
            ),
            (
                Some("<C-u>"),
                Some(&|app| {
                    let (top, cursor, _) = position(app);
                    assert_eq!((top, cursor), (0, 10));
                }),
            ),
        ],
        false,
    )
    .await
}
