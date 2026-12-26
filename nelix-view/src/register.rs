use std::{borrow::Cow, collections::HashMap, future::Future, iter, time::Duration};

use anyhow::Result;
use arc_swap::access::DynAccess;
use futures_util::FutureExt;
use nelix_core::NATIVE_LINE_ENDING;
use tokio::{sync::watch, time::timeout};

use crate::{
    Editor,
    clipboard::{ClipboardError, ClipboardProvider, ClipboardType},
};

/// How long [`Registers::read`] and the like wait for a clipboard program. They block the editor, so
/// this can't be long.
const READ_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a program may take to write the clipboard. The editor waits for that only on exit.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// A key-value store for saving sets of values.
///
/// Each register corresponds to a `char`. Most chars can be used to store any set of
/// values but a few chars are "special registers". Special registers have unique
/// behaviors when read or written to:
///
/// * Black hole (`_`): all values read and written are discarded
/// * Selection indices (`#`): index number of each selection starting at 1
/// * Selection contents (`.`)
/// * Document path (`%`): filename of the current buffer
/// * System clipboard (`*`)
/// * Primary clipboard (`+`)
pub struct Registers {
    /// The mapping of register to values.
    /// Values are stored in reverse order when inserted with `Registers::write`.
    /// The order is reversed again in `Registers::read`. This allows us to
    /// efficiently prepend new values in `Registers::push`.
    inner: HashMap<char, Vec<String>>,
    clipboard_provider: Box<dyn DynAccess<ClipboardProvider>>,
    /// Closed once the last write to a clipboard is done.
    clipboard_write: Option<watch::Receiver<()>>,
    pub last_search_register: char,
}

impl Registers {
    pub fn new(clipboard_provider: Box<dyn DynAccess<ClipboardProvider>>) -> Self {
        Self {
            inner: Default::default(),
            clipboard_provider,
            clipboard_write: None,
            last_search_register: '/',
        }
    }

    pub fn read<'a>(&'a self, name: char, editor: &'a Editor) -> Option<RegisterValues<'a>> {
        match name {
            '_' => Some(RegisterValues::new(iter::empty())),
            '#' => {
                let (view, doc) = current_ref!(editor);
                let selections = doc.selection(view.id).len();
                // ExactSizeIterator is implemented for Range<usize> but
                // not RangeInclusive<usize>.
                Some(RegisterValues::new(
                    (0..selections).map(|i| (i + 1).to_string().into()),
                ))
            }
            '.' => {
                let (view, doc) = current_ref!(editor);
                let text = doc.text().slice(..);
                Some(RegisterValues::new(doc.selection(view.id).fragments(text)))
            }
            '%' => {
                let path = doc!(editor).display_name();
                Some(RegisterValues::new(iter::once(path)))
            }
            '*' | '+' => Some(self.clipboard_values(name, self.read_clipboard(name))),
            _ => self
                .inner
                .get(&name)
                .map(|values| RegisterValues::new(values.iter().map(Cow::from).rev())),
        }
    }

    pub fn write(&mut self, name: char, mut values: Vec<String>) -> Result<()> {
        match name {
            '_' => Ok(()),
            '#' | '.' | '%' => Err(anyhow::anyhow!("Register {name} does not support writing")),
            '*' | '+' => {
                let contents = values.join(NATIVE_LINE_ENDING.as_str());
                // store values first in case clipboard write fails
                values.reverse();
                self.inner.insert(name, values);
                self.write_clipboard(name, contents)?;
                Ok(())
            }
            _ => {
                values.reverse();
                self.inner.insert(name, values);
                Ok(())
            }
        }
    }

    pub fn push(&mut self, name: char, mut value: String) -> Result<()> {
        match name {
            '_' => Ok(()),
            '#' | '.' | '%' => Err(anyhow::anyhow!("Register {name} does not support pushing")),
            '*' | '+' => {
                let contents = self.read_clipboard(name)?;
                let saved_values = self.inner.entry(name).or_default();

                if !contents_are_saved(saved_values, &contents) {
                    anyhow::bail!(
                        "Failed to push to register {name}: clipboard does not match register contents"
                    );
                }

                saved_values.push(value.clone());
                if !contents.is_empty() {
                    value.push_str(NATIVE_LINE_ENDING.as_str());
                }
                value.push_str(&contents);
                self.write_clipboard(name, value)?;

                Ok(())
            }
            _ => {
                self.inner.entry(name).or_default().push(value);
                Ok(())
            }
        }
    }

    pub fn first<'a>(&'a self, name: char, editor: &'a Editor) -> Option<Cow<'a, str>> {
        self.read(name, editor).and_then(|mut values| values.next())
    }

    pub fn last<'a>(&'a self, name: char, editor: &'a Editor) -> Option<Cow<'a, str>> {
        self.read(name, editor)
            .and_then(|mut values| values.next_back())
    }

    pub fn iter_preview(&self) -> impl Iterator<Item = (char, &str)> {
        self.inner
            .iter()
            .filter(|(name, _)| !matches!(name, '*' | '+'))
            .map(|(name, values)| {
                let preview = values
                    .last()
                    .and_then(|s| s.lines().next())
                    .unwrap_or("<empty>");

                (*name, preview)
            })
            .chain(
                [
                    ('_', "<empty>"),
                    ('#', "<selection indices>"),
                    ('.', "<selection contents>"),
                    ('%', "<document path>"),
                    ('+', "<system clipboard>"),
                    ('*', "<primary clipboard>"),
                ]
                .iter()
                .copied(),
            )
    }

    pub fn clear(&mut self) {
        self.clear_clipboard('+');
        self.clear_clipboard('*');
        self.inner.clear()
    }

    pub fn remove(&mut self, name: char) -> bool {
        match name {
            '*' | '+' => {
                self.clear_clipboard(name);
                self.inner.remove(&name);

                true
            }
            '_' | '#' | '.' | '%' => false,
            _ => self.inner.remove(&name).is_some(),
        }
    }

    fn clear_clipboard(&mut self, name: char) {
        if let Err(err) = self.write_clipboard(name, String::new()) {
            log::error!("Failed to clear {} clipboard: {err}", clipboard_name(name))
        }
    }

    /// Starts reading the register `name` without blocking, if it is a clipboard that a program
    /// has to be run for. Pass the result to [`Registers::clipboard_values`].
    pub fn fetch_clipboard(
        &self,
        name: char,
    ) -> Option<impl Future<Output = Result<String, ClipboardError>> + Send + use<>> {
        let provider = self.clipboard_provider.load();
        if !matches!(name, '*' | '+') || !provider.runs_program() {
            return None;
        }
        let provider = provider.clone();
        let last_write = self.clipboard_write.clone();
        Some(async move {
            wait_for_write(last_write).await;
            provider.get_contents(&clipboard_type(name)).await
        })
    }

    /// The values of the clipboard register `name`, given the contents of the clipboard.
    pub fn clipboard_values(
        &self,
        name: char,
        contents: Result<String, ClipboardError>,
    ) -> RegisterValues<'_> {
        values_from_clipboard(contents, self.inner.get(&name), name)
    }

    fn read_clipboard(&self, name: char) -> Result<String, ClipboardError> {
        if let Some(contents) = self.fetch_clipboard(name) {
            return tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(timeout(READ_TIMEOUT, contents))
            })
            .unwrap_or(Err(ClipboardError::TimedOut));
        }
        self.clipboard_provider
            .load()
            .get_contents(&clipboard_type(name))
            .now_or_never()
            .expect("only programs take time")
    }

    /// Changes a clipboard. If that takes a program, it runs in the background after those of
    /// earlier writes, and an error is shown later.
    fn write_clipboard(&mut self, name: char, contents: String) -> Result<(), ClipboardError> {
        let provider = self.clipboard_provider.load();
        if !provider.runs_program() {
            return provider
                .set_contents(&contents, clipboard_type(name))
                .now_or_never()
                .expect("only programs take time");
        }
        let provider = provider.clone();
        let (done, is_done) = watch::channel(());
        let last_write = self.clipboard_write.replace(is_done);
        tokio::spawn(async move {
            // Dropped at the end, which closes the channel.
            let _done = done;
            wait_for_write(last_write).await;
            let write = provider.set_contents(&contents, clipboard_type(name));
            let result = timeout(WRITE_TIMEOUT, write).await;
            if let Err(err) = result.unwrap_or(Err(ClipboardError::TimedOut)) {
                log::error!("Failed to write {} clipboard: {err}", clipboard_name(name));
                nelix_event::status::report(anyhow::Error::from(err)).await;
            }
        });
        Ok(())
    }

    /// Waits until the clipboards are written, but not for long.
    pub async fn finish_clipboard_writes(&mut self) {
        let write = wait_for_write(self.clipboard_write.take());
        if timeout(WRITE_TIMEOUT, write).await.is_err() {
            log::error!("Gave up writing the clipboard");
        }
    }

    pub fn clipboard_provider_name(&self) -> String {
        self.clipboard_provider.load().name().into_owned()
    }
}

async fn wait_for_write(write: Option<watch::Receiver<()>>) {
    if let Some(mut write) = write {
        // Nothing is ever sent, so this fails once the sender is dropped.
        let _ = write.changed().await;
    }
}

fn clipboard_type(name: char) -> ClipboardType {
    match name {
        '*' => ClipboardType::Selection,
        _ => ClipboardType::Clipboard,
    }
}

fn clipboard_name(name: char) -> &'static str {
    match clipboard_type(name) {
        ClipboardType::Clipboard => "system",
        ClipboardType::Selection => "primary",
    }
}

fn values_from_clipboard<'a>(
    contents: Result<String, ClipboardError>,
    saved_values: Option<&'a Vec<String>>,
    name: char,
) -> RegisterValues<'a> {
    match contents {
        Ok(contents) => {
            // If we're pasting the same values that we just yanked, re-use
            // the saved values. This allows pasting multiple selections
            // even when yanked to a clipboard.
            let Some(values) = saved_values else {
                return RegisterValues::new(iter::once(contents.into()));
            };

            if contents_are_saved(values, &contents) {
                RegisterValues::new(values.iter().map(Cow::from).rev())
            } else {
                RegisterValues::new(iter::once(contents.into()))
            }
        }
        Err(ClipboardError::ReadingNotSupported) => match saved_values {
            Some(values) => RegisterValues::new(values.iter().map(Cow::from).rev()),
            None => RegisterValues::new(iter::empty()),
        },
        Err(err) => {
            log::error!("Failed to read {} clipboard: {err}", clipboard_name(name));

            match saved_values {
                Some(values) => RegisterValues::new(values.iter().map(Cow::from).rev()),
                None => RegisterValues::new(iter::empty()),
            }
        }
    }
}

fn contents_are_saved(saved_values: &[String], mut contents: &str) -> bool {
    let line_ending = NATIVE_LINE_ENDING.as_str();
    let mut values = saved_values.iter().rev();

    match values.next() {
        Some(first) if contents.starts_with(first) => {
            contents = &contents[first.len()..];
        }
        None if contents.is_empty() => return true,
        _ => return false,
    }

    for value in values {
        if contents.starts_with(line_ending) && contents[line_ending.len()..].starts_with(value) {
            contents = &contents[line_ending.len() + value.len()..];
        } else {
            return false;
        }
    }

    // Anything left was added by another program.
    contents.is_empty()
}

// This is a wrapper of an iterator that is both double ended and exact size,
// and can return either owned or borrowed values. Regular registers can
// return borrowed values while some special registers need to return owned
// values.
pub struct RegisterValues<'a> {
    iter: Box<dyn DoubleEndedExactSizeIterator<Item = Cow<'a, str>> + 'a>,
}

impl<'a> RegisterValues<'a> {
    fn new(
        iter: impl DoubleEndedIterator<Item = Cow<'a, str>>
        + ExactSizeIterator<Item = Cow<'a, str>>
        + 'a,
    ) -> Self {
        Self {
            iter: Box::new(iter),
        }
    }
}

impl<'a> Iterator for RegisterValues<'a> {
    type Item = Cow<'a, str>;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl DoubleEndedIterator for RegisterValues<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.iter.next_back()
    }
}

impl ExactSizeIterator for RegisterValues<'_> {
    fn len(&self) -> usize {
        self.iter.len()
    }
}

// Each RegisterValues iterator is both double ended and exact size. We can't
// type RegisterValues as `Box<dyn DoubleEndedIterator + ExactSizeIterator>`
// because only one non-auto trait is allowed in trait objects. So we need to
// create a new trait that covers both. `RegisterValues` wraps that type so that
// trait only needs to live in this module and not be imported for all register
// callsites.
trait DoubleEndedExactSizeIterator: DoubleEndedIterator + ExactSizeIterator {}

impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedExactSizeIterator for I {}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn only_the_same_contents_are_saved() {
        let line_ending = NATIVE_LINE_ENDING.as_str();
        // Saved in reverse.
        let saved = ["b".to_owned(), "foo".to_owned()];
        let contents = format!("foo{line_ending}b");
        assert!(contents_are_saved(&saved, &contents));
        assert!(!contents_are_saved(&saved, &format!("{contents}ar")));
        assert!(!contents_are_saved(&saved, "foo"));
        assert!(!contents_are_saved(&saved[1..], "foobar"));
        assert!(!contents_are_saved(
            &saved[1..],
            &format!("foo{line_ending}")
        ));
        assert!(contents_are_saved(&[], ""));
        assert!(!contents_are_saved(&[], "foo"));
    }
}
