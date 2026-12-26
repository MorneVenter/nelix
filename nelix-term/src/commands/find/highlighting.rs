//! Highlighting and counting the matches of the current search.

use nelix_stdx::rope::Regex;
use nelix_view::{Editor, search::Search};

use crate::job;

/// Highlights all matches of a search in the current document, and counts them in the background.
pub(super) fn highlight(editor: &mut Editor, regex: &Regex, pattern: &str) {
    let doc = doc!(editor);
    if let Some(search) = &editor.search
        && search.is_for(doc, pattern)
    {
        return;
    }
    let search = Search::new(doc, regex.clone(), pattern);
    let (id, counter) = (search.id(), search.counter(doc));
    editor.search = Some(search);
    tokio::task::spawn_blocking(move || {
        let Some(matches) = counter.run() else {
            return;
        };
        job::dispatch_blocking(move |editor, _| {
            if let Some(search) = &mut editor.search {
                search.set_matches(&id, matches);
            }
        });
    });
}
