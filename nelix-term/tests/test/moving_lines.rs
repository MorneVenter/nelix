//! Moving the selected lines up and down.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn lines_move_with_their_selections() -> anyhow::Result<()> {
    test(("a\nb#[b|]#\nc\nd\n", "<A-j>", "a\nc\nb#[b|]#\nd\n")).await?;
    test(("a\nb#[b|]#\nc\nd\n", "<A-k>", "b#[b|]#\na\nc\nd\n")).await?;
    test(("a\n#[|b\nc]#\nd\n", "<A-j>", "a\nd\n#[|b\nc]#\n")).await?;
    test(("#[a|]#\nb\n#(c|)#\nd\n", "<A-j>", "b\n#[a|]#\nd\n#(c|)#\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_count_moves_lines_further() -> anyhow::Result<()> {
    test(("#[a|]#\nb\nc\nd\n", "2<A-j>", "b\nc\n#[a|]#\nd\n")).await?;
    test(("#[a|]#\nb\nc\n", "9<A-j>", "b\nc\n#[a|]#\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_line_needs_no_line_ending_to_move() -> anyhow::Result<()> {
    test(("a\n#[b|]#", "<A-k>", "#[b|]#\na")).await?;
    test(("#[a|]#\nb", "<A-j>", "b\n#[a|]#")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn moves_are_undone_one_by_one() -> anyhow::Result<()> {
    test(("#[a|]#\nb\nc\n", "<A-j><A-j>u", "b\n#[a|]#\nc\n")).await?;
    test(("#[a|]#\nb\nc\n", "<esc><A-j><A-j>uu", "#[a|]#\nb\nc\n")).await
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_past_the_edge_changes_nothing() -> anyhow::Result<()> {
    test(("#[a|]#\nb\n", "<A-k>", "#[a|]#\nb\n")).await?;
    test(("a\n#[b|]#\n", "<A-j>", "a\n#[b|]#\n")).await?;
    test(("#[\n|]#", "<A-j><A-k>", "#[\n|]#")).await
}
