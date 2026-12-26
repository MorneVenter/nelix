//! The highlights that are laid over the text.

use std::ops;

use nelix_core::{
    char_idx_at_visual_offset,
    folding::ClosedFolds,
    graphemes::{next_grapheme_boundary, prev_grapheme_boundary},
    movement::Direction,
    syntax::{self, Highlight, OverlayHighlights},
    text_annotations::TextAnnotations,
};
use nelix_stdx::rope::RopeSliceExt as _;
use nelix_view::{
    Document, Theme, View,
    document::Mode,
    editor::CursorShapeConfig,
    graphics::{CursorKind, Rect},
    search::Search,
};

use super::EditorView;

impl EditorView {
    pub fn overlay_syntax_highlights(
        doc: &Document,
        anchor: usize,
        height: u16,
        text_annotations: &TextAnnotations,
    ) -> OverlayHighlights {
        let text = doc.text().slice(..);
        let mut range = Self::viewport_byte_range(text, text_annotations.folds(), anchor, height);
        range = text.byte_to_char(range.start)..text.byte_to_char(range.end);

        text_annotations.collect_overlay_highlights(range)
    }

    pub fn doc_rainbow_highlights(
        doc: &Document,
        folds: &ClosedFolds,
        anchor: usize,
        height: u16,
        theme: &Theme,
        loader: &syntax::Loader,
    ) -> Option<OverlayHighlights> {
        let recent = doc.recent_syntax()?;
        let text = doc.text().slice(..);
        let visible_range =
            recent.byte_range_to_tree(text, Self::viewport_byte_range(text, folds, anchor, height));
        let start = syntax::child_for_byte_range(
            &recent.syntax.tree().root_node(),
            visible_range.start as u32..visible_range.end as u32,
        )
        .map_or(visible_range.start as u32, |node| node.start_byte());
        let range = start..visible_range.end as u32;

        let highlights = recent.syntax.rainbow_highlights(
            recent.text(text),
            theme.rainbow_length(),
            loader,
            range,
        );
        Some(recent.overlay_to_current(highlights))
    }

    /// Get highlight spans for document diagnostics
    pub fn doc_diagnostics_highlights_into(
        doc: &Document,
        theme: &Theme,
        overlay_highlights: &mut Vec<OverlayHighlights>,
    ) {
        // Skip redundant work if no diagnostics.
        if doc.diagnostics().is_empty() {
            return;
        }

        use nelix_core::diagnostic::{DiagnosticTag, Range, Severity};
        let get_scope_of = |scope| {
            theme
                .find_highlight_exact(scope)
                // get one of the themes below as fallback values
                .or_else(|| theme.find_highlight_exact("diagnostic"))
                .or_else(|| theme.find_highlight_exact("ui.cursor"))
                .or_else(|| theme.find_highlight_exact("ui.selection"))
                .expect(
                    "at least one of the following scopes must be defined in the theme: `diagnostic`, `ui.cursor`, or `ui.selection`",
                )
        };

        // Diagnostic tags
        let unnecessary = theme.find_highlight_exact("diagnostic.unnecessary");
        let deprecated = theme.find_highlight_exact("diagnostic.deprecated");

        let mut info_vec = Vec::new();
        let mut hint_vec = Vec::new();
        let mut warning_vec = Vec::new();
        let mut error_vec = Vec::new();
        let mut unnecessary_vec = Vec::new();
        let mut deprecated_vec = Vec::new();

        let push_diagnostic = |vec: &mut Vec<ops::Range<usize>>, range: Range| {
            // If any diagnostic overlaps ranges with the prior diagnostic,
            // merge the two together. Otherwise push a new span.
            match vec.last_mut() {
                Some(existing_range) if range.start <= existing_range.end => {
                    // This branch merges overlapping diagnostics, assuming that the current
                    // diagnostic starts on range.start or later. If this assertion fails,
                    // we will discard some part of `diagnostic`. This implies that
                    // `doc.diagnostics()` is not sorted by `diagnostic.range`.
                    debug_assert!(existing_range.start <= range.start);
                    existing_range.end = range.end.max(existing_range.end)
                }
                _ => vec.push(range.start..range.end),
            }
        };

        for diagnostic in doc.diagnostics() {
            // Separate diagnostics into different Vecs by severity.
            let vec = match diagnostic.severity() {
                Severity::Info => &mut info_vec,
                Severity::Hint => &mut hint_vec,
                Severity::Warning => &mut warning_vec,
                Severity::Error => &mut error_vec,
            };

            // If the diagnostic has tags and a non-warning/error severity, skip rendering
            // the diagnostic as info/hint and only render it as unnecessary/deprecated
            // instead. For warning/error diagnostics, render both the severity highlight and
            // the tag highlight.
            if diagnostic.tags.is_empty()
                || matches!(
                    diagnostic.severity,
                    Some(Severity::Warning | Severity::Error)
                )
            {
                push_diagnostic(vec, diagnostic.range);
            }

            for tag in &diagnostic.tags {
                match tag {
                    DiagnosticTag::Unnecessary => {
                        if unnecessary.is_some() {
                            push_diagnostic(&mut unnecessary_vec, diagnostic.range)
                        }
                    }
                    DiagnosticTag::Deprecated => {
                        if deprecated.is_some() {
                            push_diagnostic(&mut deprecated_vec, diagnostic.range)
                        }
                    }
                }
            }
        }

        if let Some(highlight) = unnecessary {
            overlay_highlights.push(OverlayHighlights::Homogeneous {
                highlight,
                ranges: unnecessary_vec,
            });
        }
        if let Some(highlight) = deprecated {
            overlay_highlights.push(OverlayHighlights::Homogeneous {
                highlight,
                ranges: deprecated_vec,
            });
        }
        overlay_highlights.extend([
            OverlayHighlights::Homogeneous {
                highlight: get_scope_of("diagnostic.info"),
                ranges: info_vec,
            },
            OverlayHighlights::Homogeneous {
                highlight: get_scope_of("diagnostic.hint"),
                ranges: hint_vec,
            },
            OverlayHighlights::Homogeneous {
                highlight: get_scope_of("diagnostic.warning"),
                ranges: warning_vec,
            },
            OverlayHighlights::Homogeneous {
                highlight: get_scope_of("diagnostic.error"),
                ranges: error_vec,
            },
        ]);
    }

    pub fn doc_document_highlights(
        doc: &Document,
        view: &View,
        theme: &Theme,
    ) -> Option<OverlayHighlights> {
        let ranges = doc.document_highlights(view.id)?;
        if ranges.is_empty() {
            return None;
        }

        let highlight = theme
            .find_highlight_exact("ui.highlight")
            .or_else(|| theme.find_highlight_exact("ui.selection"))
            .or_else(|| theme.find_highlight_exact("ui.cursor"))?;

        Some(OverlayHighlights::Homogeneous {
            highlight,
            ranges: ranges.to_vec(),
        })
    }

    /// The visible matches of a search.
    /// The colors of the lines of merge conflicts, and the same for their text.
    pub fn conflict_highlights(
        doc: &Document,
        theme: &Theme,
    ) -> (Vec<(Highlight, ops::Range<usize>)>, OverlayHighlights) {
        let text = doc.text().slice(..);
        let mut lines = Vec::new();
        for conflict in doc.conflicts() {
            let mut last = conflict.lines.start;
            let parts = [
                ("diff.conflict.ours", Some(&conflict.ours)),
                ("diff.conflict.base", conflict.base.as_ref()),
                ("diff.conflict.theirs", Some(&conflict.theirs)),
            ];
            let parts = parts
                .into_iter()
                .filter_map(|(scope, part)| Some((scope, part?.clone())));
            for (scope, part) in parts {
                lines.push(("diff.conflict.marker", last..part.start));
                last = part.end;
                lines.push((scope, part));
            }
            lines.push(("diff.conflict.marker", last..conflict.lines.end));
        }
        let lines: Vec<_> = lines
            .into_iter()
            .filter(|(_, lines)| !lines.is_empty())
            .filter_map(|(scope, lines)| Some((theme.find_highlight_exact(scope)?, lines)))
            .collect();
        let highlights = lines
            .iter()
            .map(|(highlight, lines)| {
                let chars = text.line_to_char(lines.start)..text.line_to_char(lines.end);
                (*highlight, chars)
            })
            .collect();
        (lines, OverlayHighlights::Heterogenous { highlights })
    }

    pub fn search_highlights(
        search: &Search,
        doc: &Document,
        view: &View,
        area: Rect,
        theme: &Theme,
        annotations: &TextAnnotations,
    ) -> Option<OverlayHighlights> {
        /// Only the visible part of a line longer than this is searched, and this much around it.
        const LONG_LINE: usize = 10_000;

        let highlight = theme
            .find_highlight_exact("ui.highlight.search")
            .or_else(|| theme.find_highlight_exact("ui.highlight"))
            .or_else(|| theme.find_highlight_exact("ui.selection"))?;
        let text = doc.text().slice(..);
        let folds = annotations.folds();
        let offset = doc.view_offset(view.id);
        let format = doc.text_format(area.width, None);
        let (width, height) = (usize::from(area.width), usize::from(area.height));

        let mut parts: Vec<ops::Range<usize>> = Vec::new();
        let mut line = view.first_doc_line(doc);
        for _ in 0..height {
            let mut part = text.line_to_char(line)..text.line_to_char(line + 1);
            if part.len() > LONG_LINE {
                let (first, len) = if format.soft_wrap {
                    let first = offset.anchor.max(part.start);
                    (first, (offset.vertical_offset + height) * width)
                } else {
                    let column = offset.horizontal_offset;
                    let (first, _) = char_idx_at_visual_offset(
                        text,
                        part.start,
                        0,
                        column,
                        &format,
                        annotations,
                    );
                    (first, width)
                };
                part.start = part.start.max(first.saturating_sub(LONG_LINE));
                part.end = part.end.min(first + len + LONG_LINE);
            }
            match parts.last_mut() {
                Some(last) if last.end == part.start => last.end = part.end,
                _ => parts.push(part),
            }
            let next = folds.step_lines(text, line, Direction::Forward, 1);
            if next == line {
                break;
            }
            line = next;
        }

        let ranges = parts.into_iter().flat_map(|part| {
            let matches = search.regex().find_iter(text.regex_input_at(part));
            matches
                .filter(|found| !found.is_empty())
                .map(|found| text.byte_to_char(found.start())..text.byte_to_char(found.end()))
        });
        Some(OverlayHighlights::Homogeneous {
            highlight,
            ranges: ranges.collect(),
        })
    }

    pub fn doc_document_link_highlights(
        doc: &Document,
        theme: &Theme,
    ) -> Option<OverlayHighlights> {
        let highlight = theme
            .find_highlight_exact("markup.link.url")
            .or_else(|| theme.find_highlight_exact("markup.link"))?;

        if doc.document_links.is_empty() {
            return None;
        }

        let mut ranges: Vec<ops::Range<usize>> = Vec::new();
        for link in &doc.document_links {
            if link.start >= link.end {
                continue;
            }

            match ranges.last_mut() {
                Some(existing_range) if link.start <= existing_range.end => {
                    existing_range.end = existing_range.end.max(link.end);
                }
                _ => ranges.push(link.start..link.end),
            }
        }

        if ranges.is_empty() {
            return None;
        }

        Some(OverlayHighlights::Homogeneous { highlight, ranges })
    }

    /// Get highlight spans for selections in a document view.
    pub fn doc_selection_highlights(
        mode: Mode,
        doc: &Document,
        view: &View,
        theme: &Theme,
        cursor_shape_config: &CursorShapeConfig,
        is_terminal_focused: bool,
    ) -> OverlayHighlights {
        let text = doc.text().slice(..);
        let selection = doc.selection(view.id);
        let primary_idx = selection.primary_index();

        let cursorkind = cursor_shape_config.from_mode(mode);
        let cursor_is_block = cursorkind == CursorKind::Block;

        let selection_scope = theme
            .find_highlight_exact("ui.selection")
            .expect("could not find `ui.selection` scope in the theme!");
        let primary_selection_scope = theme
            .find_highlight_exact("ui.selection.primary")
            .unwrap_or(selection_scope);

        let base_cursor_scope = theme
            .find_highlight_exact("ui.cursor")
            .unwrap_or(selection_scope);
        let base_primary_cursor_scope = theme
            .find_highlight("ui.cursor.primary")
            .unwrap_or(base_cursor_scope);

        let cursor_scope = match mode {
            Mode::Insert => theme.find_highlight_exact("ui.cursor.insert"),
            Mode::Select => theme.find_highlight_exact("ui.cursor.select"),
            Mode::Normal => theme.find_highlight_exact("ui.cursor.normal"),
        }
        .unwrap_or(base_cursor_scope);

        let primary_cursor_scope = match mode {
            Mode::Insert => theme.find_highlight_exact("ui.cursor.primary.insert"),
            Mode::Select => theme.find_highlight_exact("ui.cursor.primary.select"),
            Mode::Normal => theme.find_highlight_exact("ui.cursor.primary.normal"),
        }
        .unwrap_or(base_primary_cursor_scope);

        let mut spans = Vec::new();
        for (i, range) in selection.iter().enumerate() {
            let selection_is_primary = i == primary_idx;
            let (cursor_scope, selection_scope) = if selection_is_primary {
                (primary_cursor_scope, primary_selection_scope)
            } else {
                (cursor_scope, selection_scope)
            };

            // Special-case: cursor at end of the rope.
            if range.head == range.anchor && range.head == text.len_chars() {
                if !selection_is_primary || (cursor_is_block && is_terminal_focused) {
                    // Bar and underline cursors are drawn by the terminal
                    // BUG: If the editor area loses focus while having a bar or
                    // underline cursor (eg. when a regex prompt has focus) then
                    // the primary cursor will be invisible. This doesn't happen
                    // with block cursors since we manually draw *all* cursors.
                    spans.push((cursor_scope, range.head..range.head + 1));
                }
                continue;
            }

            let range = range.min_width_1(text);
            if range.head > range.anchor {
                // Standard case.
                let cursor_start = prev_grapheme_boundary(text, range.head);
                // non block cursors look like they exclude the cursor
                let selection_end =
                    if selection_is_primary && !cursor_is_block && mode != Mode::Insert {
                        range.head
                    } else {
                        cursor_start
                    };
                spans.push((selection_scope, range.anchor..selection_end));
                // add block cursors
                // skip primary cursor if terminal is unfocused - terminal cursor is used in that case
                if !selection_is_primary || (cursor_is_block && is_terminal_focused) {
                    spans.push((cursor_scope, cursor_start..range.head));
                }
            } else {
                // Reverse case.
                let cursor_end = next_grapheme_boundary(text, range.head);
                // add block cursors
                // skip primary cursor if terminal is unfocused - terminal cursor is used in that case
                if !selection_is_primary || (cursor_is_block && is_terminal_focused) {
                    spans.push((cursor_scope, range.head..cursor_end));
                }
                // non block cursors look like they exclude the cursor
                let selection_start = if selection_is_primary
                    && !cursor_is_block
                    && !(mode == Mode::Insert && cursor_end == range.anchor)
                {
                    range.head
                } else {
                    cursor_end
                };
                spans.push((selection_scope, selection_start..range.anchor));
            }
        }

        OverlayHighlights::Heterogenous { highlights: spans }
    }

    /// Render brace match, etc (meant for the focused view only)
    pub fn highlight_focused_view_elements(
        view: &View,
        doc: &Document,
        theme: &Theme,
    ) -> Option<OverlayHighlights> {
        // Highlight matching braces
        let recent = doc.recent_syntax()?;
        let highlight = theme.find_highlight_exact("ui.cursor.match")?;
        let text = doc.text().slice(..);
        let pos = recent.to_tree(doc.selection(view.id).primary().cursor(text));
        let pos = nelix_core::match_brackets::find_matching_bracket(
            recent.syntax,
            recent.text(text),
            pos,
        )?;
        let pos = recent.to_current(pos);
        (pos < text.len_chars()).then(|| OverlayHighlights::single(highlight, pos..pos + 1))
    }

    pub fn tabstop_highlights(doc: &Document, theme: &Theme) -> Option<OverlayHighlights> {
        let snippet = doc.active_snippet.as_ref()?;
        let highlight = theme.find_highlight_exact("tabstop")?;
        let mut ranges = Vec::new();
        for tabstop in snippet.tabstops() {
            ranges.extend(tabstop.ranges.iter().map(|range| range.start..range.end));
        }
        Some(OverlayHighlights::Homogeneous { highlight, ranges })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arc_swap::ArcSwap;
    use nelix_core::syntax;

    use super::*;

    /// The fallback for a theme without a `diagnostic` style looks like the cursor.
    #[test]
    fn diagnostic_without_severity_looks_like_a_warning() {
        let mut doc = Document::from(
            "text".into(),
            None,
            Arc::new(ArcSwap::new(
                Arc::new(nelix_view::editor::Config::default()),
            )),
            Arc::new(ArcSwap::from_pointee(syntax::Loader::default())),
        );
        let diagnostic = nelix_core::Diagnostic {
            range: nelix_core::diagnostic::Range { start: 0, end: 4 },
            ends_at_word: true,
            starts_at_word: true,
            zero_width: false,
            line: 0,
            message: "message".to_string(),
            severity: None,
            code: None,
            provider: nelix_core::diagnostic::DiagnosticProvider::Lsp {
                server_id: Default::default(),
                identifier: None,
            },
            tags: Vec::new(),
            source: None,
            data: None,
        };
        doc.replace_diagnostics([diagnostic], &[], None);
        let theme: toml::Value = toml::from_str(
            r#"
            "ui.cursor" = "blue"
            "diagnostic.warning" = "yellow"
            "#,
        )
        .unwrap();
        let theme = Theme::from(theme);
        let mut highlights = Vec::new();
        EditorView::doc_diagnostics_highlights_into(&doc, &theme, &mut highlights);
        let styles: Vec<_> = highlights
            .iter()
            .filter_map(|highlights| match highlights {
                OverlayHighlights::Homogeneous { highlight, ranges } if !ranges.is_empty() => {
                    Some(theme.highlight(*highlight))
                }
                _ => None,
            })
            .collect();
        assert_eq!(styles, [theme.get("diagnostic.warning")]);
    }
}
