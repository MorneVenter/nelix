//! `:get-option`, `:set-option` and `:toggle-option`.

use super::*;

/// Runs the commands in one editor, checking the status line after each that gives an
/// expected message.
async fn check_status(commands: &[(&str, Option<&str>)]) -> anyhow::Result<()> {
    let checks: Vec<_> = commands
        .iter()
        .map(|&(keys, expected)| {
            move |app: &Application| {
                if let Some(expected) = expected {
                    let (status, _) = app.editor.get_status().expect("a status message");
                    assert_eq!(status, expected, "after {keys}");
                }
            }
        })
        .collect();
    let inputs = commands
        .iter()
        .zip(&checks)
        .map(|((keys, _), check)| (Some(*keys), Some(check as &dyn Fn(&Application))))
        .collect();
    test_key_sequences(&mut AppBuilder::new().build()?, inputs, false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn set_option_reads_the_value_by_the_type_of_the_setting() -> anyhow::Result<()> {
    check_status(&[
        (":set scrolloff 7<ret>", None),
        (":get scrolloff<ret>", Some("7")),
        (":set Line-Number relative<ret>", None),
        (":get line-number<ret>", Some("\"relative\"")),
        (":set rulers [80, 100]<ret>", None),
        (":get rulers<ret>", Some("[80,100]")),
        (":set file-picker.max-depth 3<ret>", None),
        (":get file-picker.max-depth<ret>", Some("3")),
        (":set file-picker.max-depth null<ret>", None),
        (":get file-picker.max-depth<ret>", Some("null")),
        (
            ":set scrolloff many<ret>",
            Some("'set-option': Could not parse field `many`"),
        ),
        (
            ":set line-number both<ret>",
            Some("'set-option': Could not parse field `both`"),
        ),
        (
            ":get scroll<ret>",
            Some("'get-option': Unknown key `scroll`"),
        ),
        (
            ":set scroll 1<ret>",
            Some("'set-option': Unknown key `scroll`"),
        ),
    ])
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn soft_wrap_options_show_and_accept_their_values() -> anyhow::Result<()> {
    check_status(&[
        (":get soft-wrap.max-wrap<ret>", Some("20")),
        (":set soft-wrap.wrap-indicator +<ret>", None),
        (":get soft-wrap.wrap-indicator<ret>", Some("\"+\"")),
        (
            ":toggle soft-wrap.wrap-at-text-width<ret>",
            Some("'soft-wrap.wrap-at-text-width' is now set to true"),
        ),
    ])
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn whitespace_rendering_changes_between_a_value_and_a_table() -> anyhow::Result<()> {
    check_status(&[
        (":set whitespace.render {\"tab\": \"all\"}<ret>", None),
        (":get whitespace.render.tab<ret>", Some("\"all\"")),
        (":set whitespace.render all<ret>", None),
        (":get whitespace.render<ret>", Some("\"all\"")),
    ])
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn toggle_option_cycles_through_values() -> anyhow::Result<()> {
    check_status(&[
        (
            ":toggle search.smart-case<ret>",
            Some("'search.smart-case' is now set to false"),
        ),
        (
            ":toggle line-number absolute relative<ret>",
            Some("'line-number' is now set to \"relative\""),
        ),
        (
            ":toggle rulers [80] [100]<ret>",
            Some("'rulers' is now set to [80]"),
        ),
        (
            ":toggle rulers [80] [100]<ret>",
            Some("'rulers' is now set to [100]"),
        ),
        (
            ":toggle rulers 80<ret>",
            Some("'toggle-option': value '80' has a different type than '[100]'"),
        ),
    ])
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn names_of_options_are_completed() -> anyhow::Result<()> {
    check_status(&[(":get smart-tab.sup<tab><ret>", Some("false"))]).await
}
