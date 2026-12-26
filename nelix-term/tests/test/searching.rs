//! Matches of a search are highlighted and counted.

use nelix_term::application::Application;

use super::*;

fn summary(app: &Application) -> Option<String> {
    let editor = &app.editor;
    let (view, doc) = nelix_view::current_ref!(editor);
    editor.search.as_ref()?.summary(doc, view.id)
}

#[tokio::test(flavor = "multi_thread")]
async fn matches_are_counted_until_escape_or_an_edit() -> anyhow::Result<()> {
    let shows = |expected: Option<&'static str>| {
        move |app: &Application| {
            assert_eq!(summary(app).as_deref(), expected);
            if let Some(expected) = expected {
                let screen = app.screen();
                let area = *screen.area();
                let mut lines = (0..area.height).map(|row| {
                    let cells = (0..area.width).map(|column| screen.get(column, row).unwrap());
                    cells.map(|cell| cell.symbol.as_str()).collect::<String>()
                });
                assert!(lines.any(|line| line.contains(expected)));
            }
        }
    };
    let mut app = AppBuilder::new()
        .with_input_text("#[o|]#ne two one\none\n")
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (Some("/one"), None),
            (None, Some(&shows(Some("2/3")))),
            (Some("<ret>"), None),
            (None, Some(&shows(Some("2/3")))),
            (Some("n"), None),
            (None, Some(&shows(Some("3/3")))),
            (Some("N"), None),
            (None, Some(&shows(Some("2/3")))),
            (Some("<esc>"), Some(&shows(None))),
            (Some("n"), None),
            (None, Some(&shows(Some("3/3")))),
            (Some("ix<esc>"), Some(&shows(None))),
            (Some("/one<esc>"), Some(&shows(None))),
        ],
        false,
    )
    .await
}
