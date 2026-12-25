use super::*;

use nelix_core::movement::Direction;
use nelix_term::{application::Application, keymap::Keymaps, ui::EditorView};
use nelix_view::{ViewId, current_ref, graphics::Rect};
use tui::buffer::Buffer;

/// Without a language it folds by indentation: 0 hides 1 to 3, 1 hides 2, and 5 hides 6.
const TEXT: &str = "#[a|]#\n  b\n    c1\n  d\ne\nf\n  g1\nh\n";

/// The lines that aren't hidden in a view.
fn visible_lines(app: &Application, view_id: ViewId) -> Vec<usize> {
    let doc = app
        .editor
        .document(app.editor.tree.get(view_id).doc)
        .unwrap();
    let text = doc.text().slice(..);
    let folds = doc.closed_folds(view_id);
    let mut lines = vec![0];
    loop {
        let line = *lines.last().unwrap();
        let next = folds.step_lines(text, line, Direction::Forward, 1);
        if next == line {
            return lines;
        }
        lines.push(next);
    }
}

fn cursor_lines(app: &Application) -> Vec<usize> {
    let (view, doc) = current_ref!(app.editor);
    let text = doc.text().slice(..);
    let selection = doc.selection(view.id);
    selection
        .iter()
        .map(|range| range.cursor_line(text))
        .collect()
}

/// Draws the focused view, and returns its lines without the space at their ends.
fn draw(app: &Application) -> Vec<String> {
    let (view, doc) = current_ref!(app.editor);
    let area = Rect::new(0, 0, 60, 12);
    let mut view = view.clone();
    view.area = area;
    let mut surface = Buffer::empty(area);
    EditorView::new(Keymaps::default()).render_view(
        &app.editor,
        doc,
        &view,
        area,
        &mut surface,
        true,
    );
    (0..area.height - 1)
        .map(|y| {
            let line: String = (0..area.width)
                .map(|x| surface[(x, y)].symbol.as_str())
                .collect();
            line.trim_end().to_string()
        })
        .collect()
}

/// Runs the keys of each step, and checks the lines that are visible afterwards and the lines of
/// the cursors.
async fn check_steps(
    text: &str,
    steps: &[(&str, &[usize], &[usize])],
) -> anyhow::Result<Application> {
    let mut app = AppBuilder::new().with_input_text(text).build()?;
    for &(keys, visible, cursors) in steps {
        press(&mut app, keys).await?;
        let view_id = app.editor.tree.focus;
        assert_eq!(
            visible_lines(&app, view_id),
            visible,
            "visible after {keys}"
        );
        assert_eq!(cursor_lines(&app), cursors, "cursors after {keys}");
    }
    Ok(app)
}

async fn press(app: &mut Application, keys: &str) -> anyhow::Result<()> {
    for key in nelix_view::input::parse_macro(keys)? {
        app.handle_terminal_events(Ok(helpers::key(key))).await;
    }
    Ok(())
}

async fn finish(mut app: Application) -> anyhow::Result<()> {
    test_key_sequence(&mut app, None, None, false).await
}

/// The text, without the line endings that new lines get on Windows.
fn text(app: &Application) -> String {
    let text = current_ref!(app.editor).1.text().to_string();
    text.replace("\r\n", "\n")
}

const ALL: &[usize] = &[0, 1, 2, 3, 4, 5, 6, 7, 8];
const FOLDED: &[usize] = &[0, 4, 5, 7, 8];

#[tokio::test(flavor = "multi_thread")]
async fn toggle_fold_all_and_open_all() -> anyhow::Result<()> {
    let app = check_steps(
        TEXT,
        &[
            // The smallest fold at the cursor closes, and the cursor goes to its header.
            ("jjzf", &[0, 1, 3, 4, 5, 6, 7, 8], &[1]),
            ("zf", ALL, &[1]),
            ("jjzf", FOLDED_FIRST, &[0]),
            ("zF", FOLDED, &[0]),
            // Folds inside others keep their state.
            ("zf", &[0, 1, 3, 4, 5, 7, 8], &[0]),
            ("zO", ALL, &[0]),
            ("jjzF", FOLDED, &[0]),
            // The sticky menu has the same keys.
            ("ZOF<esc>", FOLDED, &[0]),
            // Without a fold at the cursor nothing changes.
            ("jzf", FOLDED, &[4]),
        ],
    )
    .await?;
    assert_eq!(
        app.editor.get_status().unwrap().0.as_ref(),
        "Nothing to fold here"
    );
    finish(app).await
}

const FOLDED_FIRST: &[usize] = &[0, 4, 5, 6, 7, 8];

#[tokio::test(flavor = "multi_thread")]
async fn toggles_at_every_cursor() -> anyhow::Result<()> {
    let app = check_steps(
        "#[a|]#\n  b\n  c\nd\n  #(e|)#\nf\n",
        &[
            ("zf", &[0, 3, 5, 6], &[0, 3]),
            ("zf", &[0, 1, 2, 3, 4, 5, 6], &[0, 3]),
        ],
    )
    .await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_up_and_down_steps_over_folds() -> anyhow::Result<()> {
    let app = check_steps(
        TEXT,
        &[
            ("zFj", FOLDED, &[4]),
            ("k", FOLDED, &[0]),
            ("3j", FOLDED, &[7]),
            ("2k", FOLDED, &[4]),
            ("gkgj", FOLDED, &[4]),
            ("v2j", FOLDED, &[7]),
            ("3k<esc>", FOLDED, &[0]),
            ("<C-d><C-u>", FOLDED, &[0]),
            ("<down><up>", FOLDED, &[0]),
        ],
    )
    .await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn other_movement_opens_folds() -> anyhow::Result<()> {
    let app = check_steps(
        TEXT,
        &[
            // A word on the next line, which is still in the outer fold only.
            ("zFw", &[0, 1, 3, 4, 5, 7, 8], &[1]),
            ("zFgg3gg", &[0, 1, 2, 3, 4, 5, 7, 8], &[2]),
            // A search, and going back to where a jump started.
            ("zO7ggzOgg/g1<ret>", ALL, &[6]),
            ("ggzF/g1<ret>", FOLDED_FIRST, &[6]),
            ("zO3gg<C-s>jjzF<C-o>", &[0, 1, 2, 3, 4, 5, 7, 8], &[2]),
            ("zF:7<ret>", FOLDED_FIRST, &[6]),
            // Selecting everything doesn't.
            ("ggzF%", FOLDED, &[7]),
        ],
    )
    .await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn previews_restore_folds() -> anyhow::Result<()> {
    let app = check_steps(
        TEXT,
        &[
            ("zF/c1", &[0, 1, 2, 3, 4, 5, 7, 8], &[2]),
            // Only the current match stays open.
            ("<backspace><backspace>g1", FOLDED_FIRST, &[6]),
            ("<esc>", FOLDED, &[0]),
            (":3", &[0, 1, 2, 3, 4, 5, 7, 8], &[2]),
            ("<backspace>7", FOLDED_FIRST, &[6]),
            ("<esc>", FOLDED, &[0]),
            (":3<backspace>7<ret>", FOLDED_FIRST, &[6]),
        ],
    )
    .await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn selecting_lines_steps_over_folds() -> anyhow::Result<()> {
    let app = check_steps(TEXT, &[("zFx", FOLDED, &[0])]).await?;
    {
        let (view, doc) = current_ref!(app.editor);
        assert_eq!(doc.selection(view.id).primary().to(), 2);
    }
    finish(app).await?;

    // The header alone doesn't take the hidden lines with it.
    let app = check_steps(TEXT, &[("zFxd", &[0, 2, 3, 4, 6, 7], &[0])]).await?;
    assert_eq!(text(&app), "  b\n    c1\n  d\ne\nf\n  g1\nh\n");
    finish(app).await?;

    // A selection that spans the fold does.
    let app = check_steps(TEXT, &[("zFxx", FOLDED, &[4]), ("d", &[0, 2, 3], &[0])]).await?;
    assert_eq!(text(&app), "f\n  g1\nh\n");
    finish(app).await?;

    let app = check_steps(TEXT, &[("zF3jXX", FOLDED, &[7])]).await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn copying_the_cursor_skips_hidden_lines() -> anyhow::Result<()> {
    let app = check_steps(
        TEXT,
        &[
            ("zF3C", FOLDED, &[0, 4, 5, 7]),
            (",3k<A-C>", FOLDED, &[0]),
            ("3j,3<A-C>", FOLDED, &[0, 4, 5, 7]),
        ],
    )
    .await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn folds_stay_in_place_through_edits() -> anyhow::Result<()> {
    let app = check_steps(
        TEXT,
        &[
            // Above, below and in the header.
            ("zFjOnew<esc>", &[0, 4, 5, 6, 8, 9], &[4]),
            ("ggOtop<esc>", &[0, 1, 5, 6, 7, 9, 10], &[0]),
            ("jA!<esc>", &[0, 1, 5, 6, 7, 9, 10], &[1]),
            ("uuu", FOLDED, &[4]),
            ("UUU", &[0, 1, 5, 6, 7, 9, 10], &[1]),
            // Typing below the header is typing in the fold.
            ("osub<esc>", &[0, 1, 2, 3, 5, 6, 7, 8, 10, 11], &[2]),
        ],
    )
    .await?;
    assert_eq!(
        text(&app),
        "top\na!\nsub\n  b\n    c1\n  d\nnew\ne\nf\n  g1\nh\n"
    );
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn reloading_keeps_folds() -> anyhow::Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    std::io::Write::write_all(&mut file, b"a\n  b\n  c\nd\n  e\nf\n")?;
    let mut app = AppBuilder::new().with_file(file.path(), None).build()?;
    press(&mut app, "zF").await?;
    assert_eq!(visible_lines(&app, app.editor.tree.focus), [0, 3, 5, 6]);

    std::fs::write(file.path(), "new\na\n  b\n  more\n  c\nd\n  e\nf\n")?;
    press(&mut app, ":reload<ret>").await?;
    assert_eq!(visible_lines(&app, app.editor.tree.focus), [0, 1, 5, 7, 8]);
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn splits_fold_separately() -> anyhow::Result<()> {
    let mut app = AppBuilder::new().with_input_text(TEXT).build()?;
    let first = app.editor.tree.focus;
    press(&mut app, "zF<C-w>v").await?;
    let second = app.editor.tree.focus;
    assert_ne!(first, second);
    // A split starts like the view it comes from.
    assert_eq!(visible_lines(&app, second), FOLDED);
    press(&mut app, "zO").await?;
    assert_eq!(visible_lines(&app, first), FOLDED);
    assert_eq!(visible_lines(&app, second), ALL);

    // Edits in the open one move the folds of the other.
    press(&mut app, "ggOtop<esc>3jcx<esc>").await?;
    assert_eq!(visible_lines(&app, first), [0, 1, 5, 6, 8, 9]);
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn draws_summaries_and_markers() -> anyhow::Result<()> {
    let app = check_steps(TEXT, &[("zF", FOLDED, &[0])]).await?;
    assert_eq!(
        draw(&app)[..6],
        [
            "    1▸ a  … 3 lines",
            "    5  e",
            "    6▸ f  … 1 line",
            "    8  h",
            "    ~",
            "",
        ]
    );
    finish(app).await?;

    let app = check_steps(TEXT, &[("zFzf", &[0, 1, 3, 4, 5, 7, 8], &[0])]).await?;
    assert_eq!(
        draw(&app)[..5],
        [
            "    1▾ a",
            "    2▸   b  … 1 line",
            "    4    d",
            "    5  e",
            "    6▸ f  … 1 line",
        ]
    );
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn draws_folds_with_soft_wrap() -> anyhow::Result<()> {
    let mut config = helpers::test_config();
    config.editor.soft_wrap.enable = true;
    config.editor.soft_wrap.wrap_indicator = String::new();
    let long = "word ".repeat(30);
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_input_text(format!("#[x|]# {long}end\n  hidden\n  {long}\nlast\n"))
        .build()?;
    press(&mut app, "zF").await?;
    let drawn = draw(&app);
    assert!(drawn[0].starts_with("    1▸ x word"), "{drawn:?}");
    let end = drawn.iter().position(|line| line.contains("end")).unwrap();
    assert!(end > 1);
    assert!(drawn[end].ends_with("end  … 2 lines"), "{drawn:?}");
    assert!(!drawn[1..=end].concat().contains('▸'), "{drawn:?}");
    assert_eq!(drawn[end + 1], "    4  last");
    // The line takes up two rows here.
    press(&mut app, "jj").await?;
    assert_eq!(cursor_lines(&app), [3]);
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn handles_crlf_and_a_missing_final_newline() -> anyhow::Result<()> {
    let app = check_steps(
        "#[a|]#\r\n  b\r\nc\r\n  d",
        &[
            ("zF", &[0, 2], &[0]),
            ("9j", &[0, 2], &[2]),
            ("gg", &[0, 2], &[0]),
            ("jzfj", &[0, 2, 3], &[3]),
        ],
    )
    .await?;
    finish(app).await?;

    let app = check_steps("#[a|]#\r\n  b\r\nc\r\n  d", &[("zF", &[0, 2], &[0])]).await?;
    assert_eq!(
        draw(&app)[..3],
        ["    1▸ a  … 1 line", "    3▸ c  … 1 line", ""]
    );
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn clicking_a_marker_toggles_the_fold() -> anyhow::Result<()> {
    let mut app = AppBuilder::new().with_input_text(TEXT).build()?;
    press(&mut app, "").await?;
    let (column, row) = {
        let (view, doc) = current_ref!(app.editor);
        let inner = view.inner_area(doc);
        // Between the line number and the diff gutter.
        (inner.x - 2, inner.y)
    };
    let view_id = app.editor.tree.focus;
    let mut click = async |row| {
        app.handle_terminal_events(Ok(helpers::click(column, row)))
            .await;
        visible_lines(&app, view_id)
    };
    assert_eq!(click(row).await, FOLDED_FIRST);
    // Line 5 is on the third row now.
    assert_eq!(click(row + 2).await, FOLDED);
    assert_eq!(click(row).await, [0, 1, 2, 3, 4, 5, 7, 8]);
    // This line can't fold.
    assert_eq!(click(row + 2).await, [0, 1, 2, 3, 4, 5, 7, 8]);
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn jump_labels_skip_hidden_words() -> anyhow::Result<()> {
    let app = check_steps(
        "#[o|]#ne\n  hidden\n  hidden\ntwo\nthree\n",
        // The labels go on from the cursor: "two" and then "three".
        &[("zFgwab", &[0, 3, 4, 5], &[4])],
    )
    .await?;
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn scrolling_stays_out_of_folds() -> anyhow::Result<()> {
    let mut text = String::from("#[f|]#irst\n");
    for _ in 0..200 {
        text.push_str("header\n  hidden\n  hidden\n");
    }
    text.push_str("last\n");
    let mut app = AppBuilder::new().with_input_text(text).build()?;
    press(&mut app, "zF").await?;
    for keys in [
        "<C-f>", "<C-f>", "zj", "10zj", "<C-b>", "<C-d>", "zt", "zz", "zk", "gt", "gb", "gc", "ge",
        "gg",
    ] {
        press(&mut app, keys).await?;
        let (view, doc) = current_ref!(app.editor);
        let folds = doc.closed_folds(view.id);
        assert!(!folds.is_hidden(doc.view_offset(view.id).anchor), "{keys}");
        let visible = visible_lines(&app, view.id);
        assert_eq!(visible.len(), 203, "a fold opened after {keys}");
        assert!(view.clone().is_cursor_in_view(doc, 0), "{keys}");
    }
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn folds_come_from_the_syntax_tree() -> anyhow::Result<()> {
    let mut file = tempfile::Builder::new().suffix(".rs").tempfile()?;
    std::io::Write::write_all(
        &mut file,
        b"fn main() {\n    if a {\n        b();\n    }\n}\n\nfn other() {\n    c();\n}\n",
    )?;
    let mut app = AppBuilder::new().with_file(file.path(), None).build()?;
    press(&mut app, "zF").await?;
    assert_eq!(
        visible_lines(&app, app.editor.tree.focus),
        [0, 4, 5, 6, 8, 9]
    );
    // New text can fold right away.
    press(&mut app, "zOggOfn new() {<ret>x();<esc>zf").await?;
    let visible = visible_lines(&app, app.editor.tree.focus);
    assert_eq!(visible[..3], [0, 2, 3], "{:?}", text(&app));
    finish(app).await
}

#[tokio::test(flavor = "multi_thread")]
async fn diagnostics_in_folds_are_hidden_until_they_are_visited() -> anyhow::Result<()> {
    let mut config = helpers::test_config();
    config.editor.inline_diagnostics = toml::from_str(r#"other-lines = "hint""#)?;
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_input_text(TEXT)
        .build()?;
    super::scrolling::add_diagnostics(&mut app, [0, 2, 4].into_iter());
    press(&mut app, "zF").await?;
    let drawn = draw(&app);
    let shown = |drawn: &[String]| {
        let messages = drawn.iter().filter(|line| line.contains("message"));
        messages.count()
    };
    assert_eq!(shown(&drawn), 2, "{drawn:#?}");
    assert!(drawn[0].contains("a  … 3 lines"), "{drawn:#?}");

    press(&mut app, "]d").await?;
    assert_eq!(cursor_lines(&app), [2]);
    assert_eq!(
        visible_lines(&app, app.editor.tree.focus),
        [0, 1, 2, 3, 4, 5, 7, 8]
    );
    let drawn = draw(&app);
    assert_eq!(shown(&drawn), 3, "{drawn:#?}");
    finish(app).await
}
