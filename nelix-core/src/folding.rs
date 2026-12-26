//! Finding the lines that can fold, and keeping track of the ones that are folded.
//!
//! A fold keeps its first line, the header, on the screen and hides the lines below it.
//! [`find_folds`] says what can fold and [`ClosedFolds`] holds what is folded.
//! [`TextAnnotations`](crate::text_annotations::TextAnnotations) passes the closed folds to
//! everything that lays out text.

use std::{
    collections::HashMap,
    ops::{Range, RangeInclusive},
};

use nelix_stdx::rope::RopeSliceExt;

use crate::{
    Assoc, ChangeSet, RopeSlice, Selection, Syntax,
    graphemes::prev_grapheme_boundary,
    line_ending::{get_line_ending, line_end_char_index},
    movement::Direction,
    syntax::{Loader, QueryMatchIterEvent},
    tree_sitter::Node,
};

/// Lines that can fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRange {
    /// The line that stays visible.
    pub header: usize,
    /// The last line that is hidden.
    pub last_hidden: usize,
    /// The last line that belongs to it. A closing bracket on a line of its own does, but stays
    /// visible.
    pub last: usize,
}

impl FoldRange {
    /// Every line that belongs to it, visible or not.
    pub fn lines(&self) -> RangeInclusive<usize> {
        self.header..=self.last
    }
}

/// How many lines around the ones asked for may be looked at to get their folds right.
const MAX_CONTEXT: usize = 200;

/// The folds with a header in `lines`, sorted by header, with at most one for each header.
///
/// They come from the `folds.scm` query of the language, or from the indentation if it has none.
/// Near the ends of `lines` a long fold can be cut short, so ask for all lines to know where folds
/// end.
pub fn find_folds(
    text: RopeSlice,
    syntax: Option<&Syntax>,
    loader: &Loader,
    lines: Range<usize>,
    tab_width: usize,
) -> Vec<FoldRange> {
    let lines = lines.start..lines.end.min(text.len_lines());
    match syntax {
        Some(syntax) if loader.fold_query(syntax.root_language()).is_some() => {
            syntax_folds(text, syntax, loader, lines)
        }
        _ => indent_folds(text, lines, tab_width),
    }
}

/// The smallest of `folds` that `line` belongs to. They have to be sorted by header.
pub fn innermost_fold(folds: &[FoldRange], line: usize) -> Option<FoldRange> {
    let end = folds.partition_point(|fold| fold.header <= line);
    folds[..end]
        .iter()
        .rev()
        .find(|fold| fold.lines().contains(&line))
        .copied()
}

fn is_blank(line: RopeSlice) -> bool {
    line.first_non_whitespace_char().is_none()
}

fn syntax_folds(
    text: RopeSlice,
    syntax: &Syntax,
    loader: &Loader,
    lines: Range<usize>,
) -> Vec<FoldRange> {
    // A row of comments or imports is one fold. The query only sees the part of it within its
    // range, so the range has to cover the paragraphs at both ends.
    let start = (lines.start.saturating_sub(MAX_CONTEXT)..lines.start)
        .rev()
        .find(|&line| is_blank(text.line(line)))
        .unwrap_or(lines.start.saturating_sub(MAX_CONTEXT));
    let end = (lines.end..text.len_lines())
        .take(MAX_CONTEXT)
        .find(|&line| is_blank(text.line(line)))
        .unwrap_or((lines.end + MAX_CONTEXT).min(text.len_lines()));

    let mut folds = Vec::new();
    for bytes in searched_bytes(text, syntax, start..end) {
        add_folds_in(text, syntax, loader, bytes, &mut folds);
    }
    folds.retain(|fold| lines.contains(&fold.header));

    // Keep the largest fold for each header.
    folds.sort_unstable_by_key(|fold| (fold.header, std::cmp::Reverse(fold.last_hidden)));
    folds.dedup_by_key(|fold| fold.header);
    folds
}

/// Where to look for what folds in `lines`.
///
/// Searching a very long line, such as in a minified file, takes long. It is left out if nothing
/// goes on after its end, and otherwise only its end is searched.
fn searched_bytes(text: RopeSlice, syntax: &Syntax, lines: Range<usize>) -> Vec<Range<u32>> {
    const MAX_LINE: usize = 1000;
    let mut parts: Vec<Range<u32>> = Vec::new();
    let mut start = text.line_to_byte(lines.start);
    for line in lines {
        let end = text.line_to_byte(line + 1);
        let mut searched = start;
        if end - start > MAX_LINE {
            if !is_open_at_end(syntax, start as u32..end as u32) {
                start = end;
                continue;
            }
            searched = end - MAX_LINE;
        }
        match parts.last_mut() {
            Some(part) if part.end == searched as u32 => part.end = end as u32,
            _ => parts.push(searched as u32..end as u32),
        }
        start = end;
    }
    parts
}

/// Whether a node that starts in the bytes of `line` ends on a later one.
fn is_open_at_end(syntax: &Syntax, line: Range<u32>) -> bool {
    let root = syntax.tree().root_node();
    let mut node = root.descendant_for_byte_range(line.end - 1, line.end + 1);
    while let Some(current) = node {
        let parent = current.parent();
        // The whole file doesn't fold.
        if parent.is_some() && current.start_byte() >= line.start {
            return true;
        }
        node = parent;
    }
    false
}

/// Adds the folds of everything that reaches into `bytes`.
fn add_folds_in(
    text: RopeSlice,
    syntax: &Syntax,
    loader: &Loader,
    bytes: Range<u32>,
    folds: &mut Vec<FoldRange>,
) {
    let mut groups: HashMap<_, Vec<Node>> = HashMap::new();
    let mut matches = syntax.folds(text, loader, bytes);
    while let Some(event) = matches.next() {
        let QueryMatchIterEvent::Match(mat) = event else {
            continue;
        };
        let Some(query) = loader.fold_query(matches.current_language()) else {
            continue;
        };
        let start = query
            .start_capture
            .and_then(|capture| mat.nodes_for_capture(capture).next());
        for matched in &mat.nodes {
            let node = &matched.node;
            if Some(matched.capture) == query.fold_capture {
                folds.extend(node_fold(text, start.unwrap_or(node), node));
            } else if Some(matched.capture) == query.group_capture {
                groups
                    .entry((matches.current_layer(), mat.pattern))
                    .or_default()
                    .push(node.clone());
            }
        }
    }
    for mut nodes in groups.into_values() {
        nodes.sort_unstable_by_key(|node| node.start_byte());
        for run in runs(text, &nodes) {
            folds.extend(match run.only_node {
                Some(node) => node_fold(text, node, node),
                None => FoldRange::hiding_to(run.lines.start, run.lines.end),
            });
        }
    }
}

impl FoldRange {
    /// A fold that hides everything below its header.
    fn hiding_to(header: usize, last: usize) -> Option<Self> {
        (last > header).then_some(Self {
            header,
            last_hidden: last,
            last,
        })
    }
}

/// The first and last line of a node, as `start` and an inclusive `end`.
fn node_lines(text: RopeSlice, node: &Node) -> Range<usize> {
    let len = text.len_bytes();
    let start = text.byte_to_line((node.start_byte() as usize).min(len));
    let end_byte = (node.end_byte() as usize).min(len);
    let mut end = text.byte_to_line(end_byte);
    // Some nodes include the line ending, and some the blank lines that follow.
    if end > start && text.line_to_byte(end) == end_byte {
        end -= 1;
    }
    while end > start && is_blank(text.line(end)) {
        end -= 1;
    }
    start..end
}

/// The fold from the line of `start` to the end of `node`.
fn node_fold(text: RopeSlice, start: &Node, node: &Node) -> Option<FoldRange> {
    let end = node_lines(text, node).end;
    let mut header = node_lines(text, start).start;
    if header > 0 && is_opening_line(text.line(header), text.line(header - 1)) {
        header -= 1;
    }
    let fold = FoldRange::hiding_to(header, end)?;
    if !ends_with_closing_line(text, node, header, end) {
        return Some(fold);
    }
    let mut last_hidden = end - 1;
    while last_hidden > header && is_blank(text.line(last_hidden)) {
        last_hidden -= 1;
    }
    (last_hidden > header).then_some(FoldRange {
        last_hidden,
        ..fold
    })
}

/// Whether `line` is just the `{` of what begins on the line above.
fn is_opening_line(line: RopeSlice, above: RopeSlice) -> bool {
    let mut chars = line.chars().filter(|ch| !ch.is_whitespace());
    chars.next() == Some('{')
        && chars.next().is_none()
        && above
            .last_non_whitespace_char()
            .is_some_and(|last| !matches!(above.char(last), ',' | ';' | '{' | '}' | '(' | '['))
}

/// Whether the last line only closes the node, such as `}`, `} else {`, `end` or `</div>`.
fn ends_with_closing_line(text: RopeSlice, node: &Node, header: usize, last: usize) -> bool {
    let line = text.line(last);
    let Some(indent) = line.first_non_whitespace_char() else {
        return false;
    };
    let header_indent = text.line(header).first_non_whitespace_char().unwrap_or(0);
    let byte = (text.line_to_byte(last) + line.char_to_byte(indent)) as u32;
    let Some(token) = node.descendant_for_byte_range(byte, byte + 1) else {
        return false;
    };
    let mut chars = line.chars_at(indent);
    let is_bracket = match chars.next() {
        Some('}' | ')' | ']' | '>') => true,
        Some('<') => chars.next() == Some('/'),
        Some('/') => chars.next() == Some('>'),
        _ => false,
    };
    // The last line of a Python function can be the bracket of its last statement.
    if is_bracket && (indent <= header_indent || token.parent().as_ref() == Some(node)) {
        return true;
    }
    // A keyword such as `end`. Unlike the last statement of a block, such as `pass`, it isn't
    // indented more than the header. The node can include the line ending.
    let after = token.end_byte()..node.end_byte().max(token.end_byte());
    indent <= header_indent
        && !token.is_named()
        && text
            .byte_slice(after.start as usize..after.end as usize)
            .chars()
            .all(char::is_whitespace)
}

/// Nodes on lines that directly follow each other.
struct Run<'a, 'tree> {
    /// The first and last line, as in [`node_lines`].
    lines: Range<usize>,
    only_node: Option<&'a Node<'tree>>,
    /// Whether it has whole lines, unlike a comment after some code.
    has_whole_lines: bool,
}

/// Splits nodes of one kind into rows without blank lines or other text between them.
fn runs<'a, 'tree>(text: RopeSlice, nodes: &'a [Node<'tree>]) -> Vec<Run<'a, 'tree>> {
    let mut runs: Vec<Run> = Vec::new();
    for node in nodes {
        let lines = node_lines(text, node);
        let line_start = text.line_to_byte(lines.start);
        let is_first_on_line = text
            .byte_slice(
                line_start..(node.start_byte() as usize).clamp(line_start, text.len_bytes()),
            )
            .chars()
            .all(char::is_whitespace);
        match runs.last_mut() {
            // Several nodes can share a line.
            Some(run)
                if lines.start == run.lines.end
                    || run.has_whole_lines
                        && is_first_on_line
                        && lines.start == run.lines.end + 1 =>
            {
                run.lines.end = lines.end;
                run.only_node = None;
            }
            _ => runs.push(Run {
                lines,
                only_node: Some(node),
                has_whole_lines: is_first_on_line,
            }),
        }
    }
    runs
}

/// Every line folds the lines below it that are indented more.
fn indent_folds(text: RopeSlice, lines: Range<usize>, tab_width: usize) -> Vec<FoldRange> {
    // Blank lines don't have an indentation.
    let indent = |line: RopeSlice| {
        let mut width = 0;
        for ch in line.chars() {
            match ch {
                '\t' => width += tab_width - width % tab_width,
                ch if !ch.is_whitespace() => return Some(width),
                '\n' | '\r' => return None,
                _ => width += 1,
            }
        }
        None
    };

    let mut folds: Vec<FoldRange> = Vec::new();
    // The indentation and index of folds that later lines may still belong to.
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut previous: Option<(usize, usize)> = None;
    // The last folds go on below `lines`, but only their headers have to be exact there.
    let end = lines.end.saturating_add(MAX_CONTEXT);
    for (line, content) in (lines.start..end).zip(text.lines_at(lines.start)) {
        let Some(indent) = indent(content) else {
            continue;
        };
        while open.last().is_some_and(|&(other, _)| other >= indent) {
            open.pop();
        }
        if let Some((previous_indent, header)) = previous
            && previous_indent < indent
            && header < lines.end
        {
            open.push((previous_indent, folds.len()));
            folds.push(FoldRange {
                header,
                last_hidden: line,
                last: line,
            });
        }
        if line >= lines.end && open.is_empty() {
            break;
        }
        for &(_, fold) in &open {
            folds[fold].last_hidden = line;
            folds[fold].last = line;
        }
        previous = Some((indent, line));
    }
    folds
}

/// A closed fold. It hides the characters after `start`, up to and including `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClosedFold {
    /// The line ending of the header.
    start: usize,
    /// The line ending of the last hidden line, or the end of the text if it has none.
    end: usize,
}

impl ClosedFold {
    fn hides(&self, char_idx: usize) -> bool {
        self.start < char_idx && char_idx <= self.end
    }
}

/// The closed folds of a document in one view.
///
/// Positions are those of the document's current text, so [`Self::map`] has to be called for
/// every change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClosedFolds {
    /// Sorted by `start`, which is different for each of them. They may be nested.
    folds: Vec<ClosedFold>,
    /// The folds that aren't inside another one.
    outermost: Vec<ClosedFold>,
}

impl ClosedFolds {
    /// Without any closed folds. Useful where a reference is needed.
    pub const NONE: &Self = &Self {
        folds: Vec::new(),
        outermost: Vec::new(),
    };

    pub fn is_empty(&self) -> bool {
        self.folds.is_empty()
    }

    pub fn close(&mut self, text: RopeSlice, folds: impl IntoIterator<Item = FoldRange>) {
        self.folds.extend(
            folds
                .into_iter()
                .filter(|fold| {
                    fold.header < fold.last_hidden && fold.last_hidden < text.len_lines()
                })
                .map(|fold| ClosedFold {
                    start: line_end_char_index(&text, fold.header),
                    end: line_end_char_index(&text, fold.last_hidden),
                }),
        );
        self.normalize();
    }

    fn normalize(&mut self) {
        self.folds
            .sort_unstable_by_key(|fold| (fold.start, std::cmp::Reverse(fold.end)));
        self.folds.dedup_by_key(|fold| fold.start);
        self.outermost.clear();
        for &fold in &self.folds {
            match self.outermost.last_mut() {
                // Editing can make them overlap.
                Some(last) if fold.start <= last.end => last.end = last.end.max(fold.end),
                _ => self.outermost.push(fold),
            }
        }
    }

    pub fn open_all(&mut self) {
        self.folds.clear();
        self.outermost.clear();
    }

    /// Opens the fold with the header `line`. Returns whether there is one.
    pub fn open_at_header(&mut self, text: RopeSlice, line: usize) -> bool {
        let start = line_end_char_index(&text, line);
        let Ok(index) = self.folds.binary_search_by_key(&start, |fold| fold.start) else {
            return false;
        };
        self.folds.remove(index);
        self.normalize();
        true
    }

    /// Whether `line` is the header of a closed fold.
    pub fn is_header(&self, text: RopeSlice, line: usize) -> bool {
        let start = line_end_char_index(&text, line);
        self.folds
            .binary_search_by_key(&start, |fold| fold.start)
            .is_ok()
    }

    /// The lines of each fold, to close them again after an edit.
    pub fn ranges(&self, text: RopeSlice) -> Vec<FoldRange> {
        let ranges = self.folds.iter().map(|fold| {
            let last = text.char_to_line(fold.end);
            FoldRange {
                header: text.char_to_line(fold.start),
                last_hidden: last,
                last,
            }
        });
        ranges.collect()
    }

    /// The hidden lines, in order.
    pub fn hidden_lines(&self, text: RopeSlice) -> Vec<Range<usize>> {
        let hidden =
            |fold: &ClosedFold| text.char_to_line(fold.start) + 1..text.char_to_line(fold.end) + 1;
        self.outermost.iter().map(hidden).collect()
    }

    /// How many lines are hidden below `line`.
    pub fn hidden_lines_below(&self, text: RopeSlice, line: usize) -> usize {
        let start = line_end_char_index(&text, line);
        self.end_of_fold_at(start)
            .map_or(0, |end| text.char_to_line(end) - line)
    }

    /// The end of the first header of a fold that ends at or after `char_idx`.
    pub fn next_header_end(&self, char_idx: usize) -> Option<usize> {
        let index = self.outermost.partition_point(|fold| fold.start < char_idx);
        Some(self.outermost.get(index)?.start)
    }

    /// The last hidden character of the fold whose header ends at `char_idx`.
    pub(crate) fn end_of_fold_at(&self, char_idx: usize) -> Option<usize> {
        let index = self
            .outermost
            .binary_search_by_key(&char_idx, |fold| fold.start)
            .ok()?;
        Some(self.outermost[index].end)
    }

    fn hiding(&self, char_idx: usize) -> Option<ClosedFold> {
        let index = self
            .outermost
            .partition_point(|fold| fold.start < char_idx)
            .checked_sub(1)?;
        Some(self.outermost[index]).filter(|fold| fold.hides(char_idx))
    }

    pub fn is_hidden(&self, char_idx: usize) -> bool {
        self.hiding(char_idx).is_some()
    }

    /// `char_idx`, or the end of the header if a fold hides it.
    pub fn visible_or_header(&self, char_idx: usize) -> usize {
        self.hiding(char_idx).map_or(char_idx, |fold| fold.start)
    }

    /// `char_idx`, or the first character below the fold that hides it. If nothing is below, this
    /// is the end of the header.
    pub fn visible_or_below(&self, text: RopeSlice, char_idx: usize) -> usize {
        let Some(fold) = self.hiding(char_idx) else {
            return char_idx;
        };
        match text.char_to_line(fold.end) + 1 {
            below if below < text.len_lines() => text.line_to_char(below),
            _ => fold.start,
        }
    }

    /// The visible line that is `count` lines from the visible line `line`, or the last one in
    /// that direction. A closed fold counts as one line.
    pub fn step_lines(
        &self,
        text: RopeSlice,
        mut line: usize,
        direction: Direction,
        mut count: usize,
    ) -> usize {
        let last_line = text.len_lines() - 1;
        let line_start = text.line_to_char(line.min(last_line));
        match direction {
            Direction::Forward => {
                let next = self
                    .outermost
                    .partition_point(|fold| fold.start < line_start);
                for fold in &self.outermost[next..] {
                    let header = text.char_to_line(fold.start);
                    if header >= line.saturating_add(count) {
                        break;
                    }
                    let below = text.char_to_line(fold.end) + 1;
                    if below > last_line {
                        return header;
                    }
                    count -= header - line + 1;
                    line = below;
                }
                line.saturating_add(count).min(last_line)
            }
            Direction::Backward => {
                let next = self.outermost.partition_point(|fold| fold.end < line_start);
                for fold in self.outermost[..next].iter().rev() {
                    let last_hidden = text.char_to_line(fold.end);
                    if line.saturating_sub(count) > last_hidden {
                        break;
                    }
                    count -= line - last_hidden;
                    line = text.char_to_line(fold.start);
                }
                line.saturating_sub(count)
            }
        }
    }

    /// How far apart two visible lines are on the screen, without soft wrap or virtual text.
    pub fn visible_distance(&self, text: RopeSlice, a: usize, b: usize) -> usize {
        let (first, last) = (a.min(b), a.max(b));
        let (start, end) = (text.line_to_char(first), text.line_to_char(last));
        let from = self.outermost.partition_point(|fold| fold.start < start);
        let hidden: usize = self.outermost[from..]
            .iter()
            .take_while(|fold| fold.start < end)
            .map(|fold| text.char_to_line(fold.end) - text.char_to_line(fold.start))
            .sum();
        (last - first).saturating_sub(hidden)
    }

    /// Opens the folds that hide a cursor or an end of a selected range. A fold that is selected
    /// as a whole stays closed.
    pub fn reveal(&mut self, text: RopeSlice, selection: &Selection) {
        if self.is_empty() {
            return;
        }
        let mut hidden: Vec<usize> = selection
            .iter()
            .flat_map(|range| {
                let last = if range.is_empty() {
                    range.to()
                } else {
                    prev_grapheme_boundary(text, range.to())
                };
                [range.from(), last, range.cursor(text)]
            })
            .filter(|&char_idx| self.is_hidden(char_idx))
            .collect();
        if hidden.is_empty() {
            return;
        }
        hidden.sort_unstable();
        self.folds.retain(|fold| {
            let next = hidden.partition_point(|&char_idx| char_idx <= fold.start);
            hidden
                .get(next)
                .is_none_or(|&char_idx| !fold.hides(char_idx))
        });
        self.normalize();
    }

    /// Moves the folds along with their lines when `changes` turned another text into `text`.
    ///
    /// A fold opens if its header is deleted or joined with the line below, or if nothing is left
    /// to hide.
    pub fn map(&mut self, changes: &ChangeSet, text: RopeSlice) {
        if self.is_empty() || changes.is_empty() {
            return;
        }
        let starts = MappedLineEnding::map_all(changes, self.folds.iter().map(|fold| fold.start));
        // Mapping is fast only for sorted positions, and nested folds end in another order.
        let mut by_end: Vec<usize> = (0..self.folds.len()).collect();
        by_end.sort_by_key(|&index| self.folds[index].end);
        let ends =
            MappedLineEnding::map_all(changes, by_end.iter().map(|&index| self.folds[index].end));
        for (&index, end) in by_end.iter().zip(ends) {
            self.folds[index].end = end.as_end(text);
        }
        let mut starts = starts.into_iter();
        self.folds.retain_mut(|fold| {
            let start = starts.next().and_then(|start| start.as_start(text));
            fold.start = start.unwrap_or(usize::MAX);
            fold.start < fold.end
        });
        self.normalize();
    }
}

/// Where a line ending is after a change.
#[derive(Debug, Clone, Copy)]
struct MappedLineEnding {
    /// Before text that was inserted in front of it or in its place.
    before: usize,
    /// After text that was inserted in front of it.
    at: usize,
    /// The end of its first character, before text that was inserted behind it.
    end: usize,
    /// After text that was inserted behind it or in its place.
    after: usize,
    is_end_of_text: bool,
}

impl MappedLineEnding {
    /// `positions` should be sorted.
    fn map_all(changes: &ChangeSet, positions: impl Iterator<Item = usize>) -> Vec<Self> {
        let len = changes.len;
        let mut mapped: Vec<_> = positions
            .map(|position| Self {
                before: position,
                at: position,
                end: (position + 1).min(len),
                after: (position + 1).min(len),
                is_end_of_text: position >= len,
            })
            .collect();
        changes.update_positions(mapped.iter_mut().flat_map(|it| {
            [
                (&mut it.before, Assoc::Before),
                (&mut it.at, Assoc::After),
                (&mut it.end, Assoc::Before),
                (&mut it.after, Assoc::After),
            ]
        }));
        mapped
    }

    fn is_kept(&self) -> bool {
        self.is_end_of_text || self.at < self.end
    }

    /// The end of the line that replaced the line ending, if whole lines were replaced.
    fn replacement(&self, text: RopeSlice) -> Option<usize> {
        let line = text.char_to_line(self.after);
        (self.before < self.after && line > 0 && text.line_to_char(line) == self.after)
            .then(|| line_end_char_index(&text, line - 1))
    }

    fn as_start(&self, text: RopeSlice) -> Option<usize> {
        if self.is_kept() {
            // Text typed at the end of the header is part of it, up to a new line.
            return Some(line_end_char_index(&text, text.char_to_line(self.before)));
        }
        self.replacement(text)
    }

    fn as_end(&self, text: RopeSlice) -> usize {
        let line = text.char_to_line(self.before);
        if self.is_kept() {
            return line_end_char_index(&text, line);
        }
        if let Some(end) = self.replacement(text) {
            return end;
        }
        // Without its last line, a fold ends at the one before.
        if line > 0 && text.line_to_char(line) == self.before && self.before < text.len_chars() {
            return line_end_char_index(&text, line - 1);
        }
        line_end_char_index(&text, line)
    }
}

/// The start of the line after the one that ends at `line_end`.
pub(crate) fn start_of_next_line(text: RopeSlice, line_end: usize) -> usize {
    let line_end = line_end.min(text.len_chars());
    let line = text.char_to_line(line_end);
    line_end + get_line_ending(&text.line(line)).map_or(0, |ending| ending.len_chars())
}

#[cfg(test)]
mod test;
