//! The colors behind changed lines and conflicts, for themes that don't set them.

use crate::graphics::{Color, Modifier, Style};

/// How much of the color of a change shows behind a whole line, and behind changed words.
const LINE: f32 = 0.16;
const WORDS: f32 = 0.38;

/// The scopes with the scope that their color comes from, and how strong it is. No strength means
/// that the color is for the text.
const SCOPES: [(&str, &str, Option<f32>); 8] = [
    ("diff.plus.line", "diff.plus", Some(LINE)),
    ("diff.plus.text", "diff.plus", Some(WORDS)),
    ("diff.minus.line", "diff.minus", Some(LINE)),
    ("diff.minus.text", "diff.minus", Some(WORDS)),
    ("diff.conflict.ours", "diff.plus", Some(LINE)),
    ("diff.conflict.base", "diff.minus", Some(LINE)),
    ("diff.conflict.theirs", "diff.delta", Some(LINE)),
    ("diff.conflict.marker", "diff.delta.conflict", None),
];

/// The scopes that a theme leaves out, with styles made from its other colors.
pub(super) fn missing_styles(get: impl Fn(&str) -> Option<Style>) -> Vec<(&'static str, Style)> {
    let background = get("ui.background").and_then(|style| style.bg);
    let color = |scope: &str| {
        let (scope, default) = match scope {
            "diff.plus" => (scope, Color::Green),
            "diff.minus" => (scope, Color::Red),
            "diff.delta.conflict" if get(scope).is_some() => (scope, Color::Yellow),
            _ => ("diff.delta", Color::Blue),
        };
        let style = get(scope).unwrap_or_default();
        style.fg.or(style.bg).unwrap_or(default)
    };
    let missing = SCOPES.iter().filter(|(scope, ..)| get(scope).is_none());
    missing
        .map(|&(scope, source, strength)| {
            let color = color(source);
            let style = match (strength, background) {
                (None, _) => Style::default().fg(color).add_modifier(Modifier::BOLD),
                (Some(strength), Some(background)) => match mix(background, color, strength) {
                    Some(mixed) => Style::default().bg(mixed),
                    None => plain(color, strength),
                },
                (Some(strength), None) => plain(color, strength),
            };
            (scope, style)
        })
        .collect()
}

/// For terminals with 16 colors, and themes that use the background of the terminal.
fn plain(color: Color, strength: f32) -> Style {
    let style = Style::default().fg(color);
    if strength > LINE {
        style.add_modifier(Modifier::REVERSED)
    } else {
        style
    }
}

fn mix(background: Color, color: Color, strength: f32) -> Option<Color> {
    let (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) = (background, color) else {
        return None;
    };
    let mix = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * strength).round() as u8
    };
    Some(Color::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2)))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn colors_are_mixed_with_the_background() {
        let get = |scope: &str| match scope {
            "ui.background" => Some(Style::default().bg(Color::Rgb(0, 0, 0))),
            "diff.plus" => Some(Style::default().fg(Color::Rgb(0, 100, 200))),
            "diff.minus.line" => Some(Style::default()),
            _ => None,
        };
        let styles = missing_styles(get);
        let find = |scope| styles.iter().find(|(it, _)| *it == scope).map(|it| it.1);
        let expected = Style::default().bg(Color::Rgb(0, 16, 32));
        assert_eq!(find("diff.plus.line"), Some(expected));
        // The theme sets this one.
        assert_eq!(find("diff.minus.line"), None);
        // These have no color that can be mixed.
        let expected = Style::default()
            .fg(Color::Red)
            .add_modifier(Modifier::REVERSED);
        assert_eq!(find("diff.minus.text"), Some(expected));
        let expected = Style::default().fg(Color::Blue);
        assert_eq!(find("diff.conflict.theirs"), Some(expected));
    }
}
