//! The search whose matches are highlighted.

use std::sync::{Arc, Weak};

use nelix_core::Rope;
use nelix_stdx::rope::{Regex, RopeSliceExt as _};

use crate::{Document, DocumentId, ViewId};

/// Counting stops here, so that it doesn't take long in a huge file.
pub const MAX_COUNT: usize = 10_000;

/// A search in one document. It is over once the text changes.
#[derive(Debug)]
pub struct Search {
    regex: Regex,
    pattern: String,
    doc: DocumentId,
    version: i32,
    matches: Option<Matches>,
    /// Lets the count stop when this is dropped.
    alive: Arc<()>,
}

/// Where the matches in a text start, in bytes.
#[derive(Debug)]
pub struct Matches {
    starts: Vec<usize>,
    /// Whether there are more.
    is_cut_off: bool,
}

/// Counts the matches of a search. This can take long.
pub struct Counter {
    regex: Regex,
    text: Rope,
    search: Weak<()>,
}

impl Counter {
    /// Returns nothing if the search is over.
    pub fn run(self) -> Option<Matches> {
        let slice = self.text.slice(..);
        let mut starts = Vec::new();
        for found in self.regex.find_iter(slice.regex_input()) {
            if self.search.strong_count() == 0 {
                return None;
            }
            // Searching skips these too.
            if found.end() == 0 {
                continue;
            }
            if starts.len() == MAX_COUNT {
                return Some(Matches {
                    starts,
                    is_cut_off: true,
                });
            }
            starts.push(found.start());
        }
        Some(Matches {
            starts,
            is_cut_off: false,
        })
    }
}

impl Search {
    pub fn new(doc: &Document, regex: Regex, pattern: &str) -> Self {
        Self {
            regex,
            pattern: pattern.to_owned(),
            doc: doc.id(),
            version: doc.version(),
            matches: None,
            alive: Arc::new(()),
        }
    }

    pub fn counter(&self, doc: &Document) -> Counter {
        Counter {
            regex: self.regex.clone(),
            text: doc.text().clone(),
            search: Arc::downgrade(&self.alive),
        }
    }

    /// Whether this is about the current text of `doc`.
    pub fn is_in(&self, doc: &Document) -> bool {
        self.doc == doc.id() && self.version == doc.version()
    }

    pub fn is_for(&self, doc: &Document, pattern: &str) -> bool {
        self.is_in(doc) && self.pattern == pattern
    }

    pub fn regex(&self) -> &Regex {
        &self.regex
    }

    /// Takes the result of [`Self::counter`] if it was for this search.
    pub fn set_matches(&mut self, search: &Weak<()>, matches: Matches) {
        if std::ptr::eq(search.as_ptr(), Arc::as_ptr(&self.alive)) {
            self.matches = Some(matches);
        }
    }

    /// Tells this search from others.
    pub fn id(&self) -> Weak<()> {
        Arc::downgrade(&self.alive)
    }

    /// Which match is selected and how many there are, such as `3/17`, once they are counted.
    pub fn summary(&self, doc: &Document, view_id: ViewId) -> Option<String> {
        let matches = self.matches.as_ref().filter(|_| self.is_in(doc))?;
        let count = matches.starts.len();
        let more = if matches.is_cut_off { "+" } else { "" };
        if count == 0 {
            return Some("no matches".into());
        }
        let selected = doc.selection(view_id).primary().from();
        let selected = matches
            .starts
            .binary_search(&doc.text().char_to_byte(selected));
        Some(match selected {
            Ok(index) => format!("{}/{count}{more}", index + 1),
            Err(_) if count == 1 => "1 match".into(),
            Err(_) => format!("{count}{more} matches"),
        })
    }
}
