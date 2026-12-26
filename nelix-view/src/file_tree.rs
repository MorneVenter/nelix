//! What the file tree shows: which folders are open, what is selected and marked, and which rows
//! that makes.
//!
//! Nothing here reads the file system, except [`listing`] and [`git`], which are meant for
//! background threads. [`FileTree::open_folders`] says what has to be read, and the results go to
//! [`FileTree::set_contents`].

use std::{
    collections::{BTreeSet, HashSet, VecDeque},
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

use nelix_core::movement::Direction;

pub mod git;
pub mod listing;
pub mod targets;

use listing::{Contents, Entry};

/// A line of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: PathBuf,
    /// How many folders below the root it is in.
    pub depth: usize,
    pub is_folder: bool,
    pub is_link: bool,
    /// Whether the rows of its contents follow.
    pub is_open: bool,
    /// Whether it or a folder around it is hidden or ignored by git.
    pub is_dimmed: bool,
}

#[derive(Debug, Default)]
struct Filter {
    query: String,
    /// Everything in the workspace, once that was read. Until then only what is loaded is found.
    index: Option<Contents>,
}

#[derive(Debug)]
pub struct FileTree {
    root: PathBuf,
    contents: Contents,
    /// Open folders. Those inside a closed one stay as they were.
    open: HashSet<PathBuf>,
    show_hidden: bool,
    marked: BTreeSet<PathBuf>,
    filter: Option<Filter>,
    /// Folders that were opened along with the one around them. The ones inside follow once it is
    /// known what is in them.
    expanding: HashSet<PathBuf>,
    /// How many more folders may open that way.
    expandable: usize,
    /// Selected as soon as it shows up.
    awaited: Option<PathBuf>,
    /// The first row is the root, so there is always one.
    rows: Vec<Row>,
    selected: usize,
}

impl FileTree {
    pub fn new(root: PathBuf) -> Self {
        let mut tree = Self {
            open: HashSet::from([root.clone()]),
            root,
            contents: Contents::new(),
            show_hidden: true,
            marked: BTreeSet::new(),
            filter: None,
            expanding: HashSet::new(),
            expandable: 0,
            awaited: None,
            rows: Vec::new(),
            selected: 0,
        };
        tree.update_rows();
        tree
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The index of the selected row.
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_row(&self) -> &Row {
        &self.rows[self.selected]
    }

    /// The folders whose contents are shown, or will be once they are known.
    pub fn open_folders(&self) -> HashSet<PathBuf> {
        let is_shown = |folder: &&PathBuf| {
            folder
                .ancestors()
                .take_while(|it| it.starts_with(&self.root))
                .all(|it| self.open.contains(it))
        };
        self.open.iter().filter(is_shown).cloned().collect()
    }

    /// Sets what is in a folder, or `None` if it can't be read.
    pub fn set_contents(&mut self, folder: PathBuf, entries: Option<Vec<Entry>>) {
        match entries {
            Some(entries) => {
                self.contents.insert(folder.clone(), entries);
                if self.expanding.remove(&folder) {
                    self.expand(folder);
                }
            }
            None => {
                self.contents.remove(&folder);
                self.expanding.remove(&folder);
                if folder != self.root {
                    self.open.remove(&folder);
                }
            }
        }
        self.update_rows();
    }

    /// Sets what the filter searches, see [`listing::read_all`].
    pub fn set_index(&mut self, index: Contents) {
        if let Some(filter) = &mut self.filter {
            filter.index = Some(index);
            self.update_rows();
            if self.selected == 0 {
                self.select_first_match();
            }
        }
    }

    /// Selects the row at `index`, or the last one if there are fewer.
    pub fn select(&mut self, index: usize) {
        self.awaited = None;
        self.selected = index.min(self.rows.len() - 1);
    }

    pub fn move_down(&mut self, count: usize) {
        self.select(self.selected.saturating_add(count));
    }

    pub fn move_up(&mut self, count: usize) {
        self.select(self.selected.saturating_sub(count));
    }

    /// Opens the selected folder. If it is open already, goes to the first item in it. Does
    /// nothing to a file.
    pub fn open_selected(&mut self) {
        let row = self.selected_row();
        if !row.is_folder {
            return;
        }
        if row.is_open {
            let depth = row.depth;
            if self.rows.get(self.selected + 1).is_some_and(|next| {
                // The items right below the root aren't indented any further than others.
                next.depth > depth
            }) {
                self.move_down(1);
            }
            return;
        }
        let path = row.path.clone();
        if self.filter.is_some() {
            // Shows what is in it, rather than what matches.
            self.clear_filter();
            self.reveal(&path);
        }
        self.open.insert(path);
        self.update_rows();
    }

    /// Closes the selected folder, or goes to the folder that the selected item is in.
    pub fn close_selected(&mut self) {
        let row = self.selected_row();
        if row.is_open && row.depth > 0 && self.filter.is_none() {
            let path = row.path.clone();
            self.open.remove(&path);
            self.awaited = None;
            self.update_rows();
            return;
        }
        self.select_parent();
    }

    /// Goes to the folder that the selected item is in.
    pub fn select_parent(&mut self) {
        let depth = self.selected_row().depth;
        let parent = self.rows[..self.selected]
            .iter()
            .rposition(|row| row.depth < depth);
        if let Some(parent) = parent {
            self.select(parent);
        }
    }

    /// Closes all folders. If the selected item disappears, the folder that it was in is selected.
    pub fn close_all(&mut self) {
        self.clear_filter();
        self.expanding.clear();
        let selected = self.selected_row().path.clone();
        self.open = HashSet::from([self.root.clone()]);
        self.awaited = selected
            .ancestors()
            .find(|path| path.parent() == Some(&self.root))
            .map(Path::to_owned);
        self.update_rows();
        self.awaited = None;
    }

    /// Opens the selected folder, or the one around the selected file, and everything in it. Leaves
    /// out what git ignores, and stops at a limit. Folders that aren't loaded yet follow once they
    /// are.
    pub fn open_all_in_selected(&mut self) {
        const MAX_FOLDERS: usize = 500;

        let folder = self.target_folder().to_owned();
        let selected = self.selected_row().path.clone();
        self.clear_filter();
        self.reveal(&selected);
        self.open.insert(folder.clone());
        self.expandable = MAX_FOLDERS;
        self.expand(folder);
        self.update_rows();
    }

    /// Opens the folders in an open one, and those in there.
    fn expand(&mut self, folder: PathBuf) {
        let mut folders = VecDeque::from([folder]);
        while let Some(folder) = folders.pop_front() {
            let Some(entries) = self.contents.get(&folder) else {
                self.expanding.insert(folder);
                continue;
            };
            for entry in entries {
                // A link could lead around in circles.
                let is_left_out = !entry.is_folder
                    || entry.is_link
                    || entry.is_ignored
                    || entry.name == ".git"
                    || entry.is_hidden() && !self.show_hidden;
                if is_left_out {
                    continue;
                }
                if self.expandable == 0 {
                    return;
                }
                self.expandable -= 1;
                let path = folder.join(&entry.name);
                self.open.insert(path.clone());
                folders.push_back(path);
            }
        }
    }

    /// Goes to the next file in `changes`, or the previous one, also in a closed folder. Returns
    /// whether there is one.
    pub fn select_change(&mut self, changes: &git::Changes, direction: Direction) -> bool {
        let is_shown = |path: &Path| {
            let inside = path.strip_prefix(&self.root).unwrap_or(path);
            let is_hidden = |name: &OsStr| name.as_encoded_bytes().starts_with(b".");
            self.show_hidden || !inside.iter().any(is_hidden)
        };
        let folders: HashSet<_> = changes.keys().filter_map(|path| path.parent()).collect();
        let files = changes
            .iter()
            .filter(|(path, change)| {
                change.kind != git::Kind::Deleted
                    && !folders.contains(path.as_path())
                    && is_shown(path)
            })
            .map(|(path, _)| (Place::new(path, false), path));
        let row = self.selected_row();
        let selected = Place::new(&row.path, row.is_folder);
        let found = match direction {
            Direction::Forward => files.filter(|(place, _)| *place > selected).min(),
            Direction::Backward => files.filter(|(place, _)| *place < selected).max(),
        };
        let Some((_, path)) = found else {
            return false;
        };
        self.clear_filter();
        self.reveal(path);
        true
    }

    /// Opens or closes the selected folder.
    pub fn toggle_selected(&mut self) {
        let row = self.selected_row();
        if row.is_open {
            if row.depth > 0 {
                self.close_selected();
            }
        } else {
            self.open_selected();
        }
    }

    /// Selects `path` and opens the folders around it. If they aren't loaded yet, that happens
    /// once they are, unless something else is selected before.
    pub fn reveal(&mut self, path: &Path) {
        if !path.starts_with(&self.root) || self.selected_row().path == path {
            return;
        }
        let around = path.ancestors().skip(1);
        for folder in around.take_while(|it| it.starts_with(&self.root)) {
            self.open.insert(folder.to_owned());
        }
        self.awaited = Some(path.to_owned());
        self.update_rows();
    }

    pub fn shows_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Shows or hides what is hidden or ignored by git.
    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        if let Some(filter) = &mut self.filter {
            // It was read with the other choice.
            filter.index = None;
        }
        self.update_rows();
    }

    pub fn marked(&self) -> &BTreeSet<PathBuf> {
        &self.marked
    }

    pub fn toggle_mark(&mut self) {
        let row = self.selected_row();
        if row.depth == 0 {
            return;
        }
        let path = row.path.clone();
        if !self.marked.remove(&path) {
            self.marked.insert(path);
        }
    }

    pub fn clear_marks(&mut self) {
        self.marked.clear();
    }

    /// What an operation is about: the marked items, or else the selected one. An item in a marked
    /// folder isn't listed separately. The root is left out.
    pub fn targets(&self) -> Vec<PathBuf> {
        if !self.marked.is_empty() {
            return targets::outermost(&self.marked);
        }
        let row = self.selected_row();
        if row.depth == 0 {
            return Vec::new();
        }
        vec![row.path.clone()]
    }

    /// Where to put something new: the selected folder, or the one that the selected file is in.
    pub fn target_folder(&self) -> &Path {
        let row = self.selected_row();
        match row.path.parent() {
            Some(parent) if !row.is_folder => parent,
            _ => &row.path,
        }
    }

    pub fn filter(&self) -> Option<&str> {
        self.filter.as_ref().map(|filter| filter.query.as_str())
    }

    /// Whether the filter still has to be given everything there is.
    pub fn needs_index(&self) -> bool {
        self.filter.as_ref().is_some_and(|it| it.index.is_none())
    }

    /// Only shows items that contain each word of `query` in their name, or in their path if the
    /// word has a separator. Selects the first one.
    pub fn set_filter(&mut self, query: &str) {
        let filter = self.filter.get_or_insert_default();
        filter.query = query.to_owned();
        if query.trim().is_empty() {
            self.update_rows();
            return;
        }
        self.update_rows();
        self.select_first_match();
    }

    fn select_first_match(&mut self) {
        let Some(filter) = &self.filter else {
            return;
        };
        let words = Words::new(&filter.query);
        let is_match = |row: &Row| row.depth > 0 && words.match_path(&self.root, &row.path);
        let first = self.rows.iter().position(is_match);
        self.select(first.unwrap_or(0));
    }

    /// Shows everything again, and keeps the selection.
    pub fn clear_filter(&mut self) {
        if self.filter.take().is_none() {
            return;
        }
        let selected = self.selected_row().path.clone();
        self.update_rows();
        self.reveal(&selected);
    }

    fn update_rows(&mut self) {
        let old = self.rows.get(self.selected).map(|row| row.path.clone());
        let mut rows = vec![Row {
            path: self.root.clone(),
            depth: 0,
            is_folder: true,
            is_link: false,
            is_open: true,
            is_dimmed: false,
        }];
        let filter = self.filter.as_ref();
        match filter.filter(|filter| !filter.query.trim().is_empty()) {
            Some(filter) => {
                let search = Search {
                    root: &self.root,
                    contents: filter.index.as_ref().unwrap_or(&self.contents),
                    words: Words::new(&filter.query),
                    show_hidden: self.show_hidden,
                };
                search.add_matches(&self.root, 1, false, &mut rows);
            }
            None => self.add_contents(&self.root, 1, false, &mut rows),
        }
        self.rows = rows;

        let index_of = |path: &Path| self.rows.iter().position(|row| row.path == path);
        if let Some(index) = self.awaited.as_deref().and_then(index_of) {
            self.awaited = None;
            self.selected = index;
        } else {
            // If the selected item is gone, the one after it takes its place.
            let index = old.as_deref().and_then(index_of);
            self.selected = index.unwrap_or(self.selected).min(self.rows.len() - 1);
        }
    }

    fn add_contents(&self, folder: &Path, depth: usize, is_dimmed: bool, rows: &mut Vec<Row>) {
        for entry in self.contents.get(folder).into_iter().flatten() {
            if entry.is_hidden() && !self.show_hidden {
                continue;
            }
            let path = folder.join(&entry.name);
            let is_dimmed = is_dimmed || entry.is_hidden();
            let is_open = entry.is_folder && self.open.contains(&path);
            let row = entry.row(path, depth, is_open, is_dimmed);
            let inside = is_open.then(|| row.path.clone());
            rows.push(row);
            if let Some(folder) = inside {
                self.add_contents(&folder, depth + 1, is_dimmed, rows);
            }
        }
    }
}

impl Entry {
    fn row(&self, path: PathBuf, depth: usize, is_open: bool, is_dimmed: bool) -> Row {
        Row {
            path,
            depth,
            is_folder: self.is_folder,
            is_link: self.is_link,
            is_open,
            is_dimmed,
        }
    }
}

/// Orders paths as they are in the tree: a folder before what is in it, and folders before files.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Place(Vec<(bool, String, OsString)>);

impl Place {
    fn new(path: &Path, is_folder: bool) -> Self {
        let count = path.iter().count();
        let parts = path.iter().enumerate().map(|(index, name)| {
            let is_file = !is_folder && index + 1 == count;
            (is_file, name.to_string_lossy().to_lowercase(), name.into())
        });
        Self(parts.collect())
    }
}

/// The words of a filter. Upper case only matters in a word that has some.
struct Words(Vec<(String, bool)>);

impl Words {
    fn new(query: &str) -> Self {
        let words = query.split_whitespace().map(|word| {
            let match_case = word.chars().any(char::is_uppercase);
            (word.replace('\\', "/"), match_case)
        });
        Self(words.collect())
    }

    fn need_path(&self) -> bool {
        self.0.iter().any(|(word, _)| word.contains('/'))
    }

    /// `path` is relative to the root and only needed if [`Self::need_path`].
    fn matches(&self, name: &str, path: &str) -> bool {
        let (lower_name, lower_path) = (name.to_lowercase(), path.to_lowercase());
        self.0.iter().all(|(word, match_case)| {
            let text = match (word.contains('/'), match_case) {
                (false, true) => name,
                (false, false) => &lower_name,
                (true, true) => path,
                (true, false) => &lower_path,
            };
            text.contains(word)
        })
    }

    fn match_path(&self, root: &Path, path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let relative = path.strip_prefix(root).unwrap_or(path);
        self.matches(&name, &relative.to_string_lossy().replace('\\', "/"))
    }
}

struct Search<'a> {
    root: &'a Path,
    contents: &'a Contents,
    words: Words,
    show_hidden: bool,
}

impl Search<'_> {
    /// Adds the matching items in `folder`, along with the folders that lead to them.
    fn add_matches(&self, folder: &Path, depth: usize, is_dimmed: bool, rows: &mut Vec<Row>) {
        for entry in self.contents.get(folder).into_iter().flatten() {
            if entry.is_hidden() && !self.show_hidden {
                continue;
            }
            // Paths are only built where they are needed, because there can be a lot of files.
            let matches = if self.words.need_path() {
                self.words.match_path(self.root, &folder.join(&entry.name))
            } else {
                self.words.matches(&entry.name.to_string_lossy(), "")
            };
            if !matches && !entry.is_folder {
                continue;
            }
            let path = folder.join(&entry.name);
            let is_dimmed = is_dimmed || entry.is_hidden();
            let index = rows.len();
            rows.push(entry.row(path.clone(), depth, false, is_dimmed));
            if entry.is_folder {
                self.add_matches(&path, depth + 1, is_dimmed, rows);
                if rows.len() > index + 1 {
                    rows[index].is_open = true;
                } else if !matches {
                    rows.pop();
                }
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn entry(name: &str) -> Entry {
        Entry {
            name: name.trim_end_matches('/').into(),
            is_folder: name.ends_with('/'),
            is_link: false,
            is_ignored: name == "target/",
        }
    }

    /// The root holds `.hidden`, `a/` with `inner/` and `one`, `target/` with `out`, and `two`.
    fn contents() -> Vec<(PathBuf, Vec<Entry>)> {
        let folder = |path: &str, names: &[&str]| {
            let entries = names.iter().map(|name| entry(name)).collect();
            (root().join(path), entries)
        };
        vec![
            (
                root(),
                ["a/", "target/", ".hidden", "Two"].map(entry).into(),
            ),
            folder("a", &["inner/", "one"]),
            folder("a/inner", &["deep"]),
            folder("target", &["out"]),
        ]
    }

    fn root() -> PathBuf {
        PathBuf::from("root")
    }

    fn tree() -> FileTree {
        let mut tree = FileTree::new(root());
        for (folder, entries) in contents() {
            tree.set_contents(folder, Some(entries));
        }
        tree
    }

    /// The names of the rows, indented, and `>` before the selected one.
    fn shown(tree: &FileTree) -> Vec<String> {
        let rows = tree.rows().iter().enumerate().skip(1);
        rows.map(|(index, row)| {
            let mark = if index == tree.selected() { ">" } else { "" };
            let name = row.path.file_name().unwrap().to_string_lossy();
            format!("{mark}{}{name}", " ".repeat(row.depth - 1))
        })
        .collect()
    }

    fn select(tree: &mut FileTree, path: &str) {
        let path = root().join(path);
        let index = tree.rows().iter().position(|row| row.path == path);
        tree.select(index.unwrap());
    }

    #[test]
    fn folders_open_and_close() {
        let mut tree = tree();
        assert_eq!(shown(&tree), ["a", "target", ".hidden", "Two"]);
        tree.move_down(1);
        tree.open_selected();
        assert_eq!(
            shown(&tree),
            [">a", " inner", " one", "target", ".hidden", "Two"]
        );
        // Again goes inside, and back.
        tree.open_selected();
        assert_eq!(tree.selected_row().path, root().join("a/inner"));
        tree.open_selected();
        tree.close_selected();
        tree.close_selected();
        assert_eq!(tree.selected_row().path, root().join("a"));
        tree.close_selected();
        assert_eq!(shown(&tree), [">a", "target", ".hidden", "Two"]);
        tree.close_selected();
        assert_eq!(tree.selected(), 0);
        tree.close_selected();
        assert_eq!(tree.rows().len(), 5, "the root stays open");
    }

    #[test]
    fn only_folders_that_show_have_to_be_read() {
        let mut tree = FileTree::new(root());
        assert_eq!(tree.open_folders(), HashSet::from([root()]));
        tree.reveal(&root().join("a/inner/deep"));
        let all = ["", "a", "a/inner"].map(|path| root().join(path));
        assert_eq!(tree.open_folders(), HashSet::from(all));
        for (folder, entries) in contents() {
            tree.set_contents(folder, Some(entries));
        }
        select(&mut tree, "a");
        tree.close_selected();
        assert_eq!(tree.open_folders(), HashSet::from([root()]));
    }

    #[test]
    fn revealing_waits_for_the_folders_to_load() {
        let mut tree = FileTree::new(root());
        tree.reveal(&root().join("a/inner/deep"));
        assert_eq!(tree.selected(), 0);
        for (folder, entries) in contents() {
            tree.set_contents(folder, Some(entries));
        }
        assert_eq!(tree.selected_row().path, root().join("a/inner/deep"));

        // Moving away cancels it.
        let mut tree = FileTree::new(root());
        tree.reveal(&root().join("a/one"));
        tree.move_down(1);
        for (folder, entries) in contents() {
            tree.set_contents(folder, Some(entries));
        }
        assert_eq!(tree.selected(), 0);

        let mut tree = FileTree::new(root());
        tree.reveal(Path::new("elsewhere/file"));
        assert_eq!(tree.open_folders().len(), 1);
    }

    #[test]
    fn the_selection_follows_its_item() {
        let mut tree = tree();
        select(&mut tree, "Two");
        let mut entries = contents()[0].1.clone();
        entries.insert(0, entry("new/"));
        tree.set_contents(root(), Some(entries.clone()));
        assert_eq!(tree.selected_row().path, root().join("Two"));

        // The next one is selected if it goes away, or else the last one.
        select(&mut tree, "target");
        entries.retain(|entry| entry.name != "target");
        tree.set_contents(root(), Some(entries.clone()));
        assert_eq!(tree.selected_row().path, root().join(".hidden"));
        tree.set_contents(root(), Some(Vec::new()));
        assert_eq!(tree.selected(), 0);
    }

    #[test]
    fn hidden_and_ignored_items_are_dimmed_or_left_out() {
        let mut tree = tree();
        select(&mut tree, "target");
        tree.open_selected();
        let rows = tree.rows().iter().filter(|row| row.is_dimmed);
        let dimmed: Vec<_> = rows.map(|row| row.path.clone()).collect();
        let expected = ["target", "target/out", ".hidden"].map(|path| root().join(path));
        assert_eq!(dimmed, expected);

        tree.toggle_hidden();
        assert_eq!(shown(&tree), ["a", ">Two"]);
        tree.toggle_hidden();
        assert_eq!(tree.rows().len(), 6);
    }

    #[test]
    fn operations_are_about_marked_items_or_the_selected_one() {
        let mut tree = tree();
        assert!(tree.targets().is_empty(), "never the root");
        tree.toggle_mark();
        assert!(tree.marked().is_empty());
        assert_eq!(tree.target_folder(), root());

        select(&mut tree, "a");
        assert_eq!(tree.target_folder(), root().join("a"));
        tree.open_selected();
        select(&mut tree, "a/one");
        assert_eq!(tree.targets(), [root().join("a/one")]);
        assert_eq!(tree.target_folder(), root().join("a"));

        for path in ["a/one", "a", "Two"] {
            select(&mut tree, path);
            tree.toggle_mark();
        }
        assert_eq!(tree.targets(), [root().join("Two"), root().join("a")]);
        tree.toggle_mark();
        assert_eq!(tree.targets(), [root().join("a")]);
    }

    #[test]
    fn a_filter_shows_matches_and_the_folders_around_them() {
        let mut tree = tree();
        tree.set_filter("");
        assert_eq!(shown(&tree).len(), 4);
        tree.set_filter("DEEP");
        assert!(shown(&tree).is_empty(), "upper case has to match");
        tree.set_filter("dee");
        assert_eq!(shown(&tree), ["a", " inner", ">  deep"].map(fix));
        tree.set_filter("two");
        assert_eq!(shown(&tree), [">Two"]);
        tree.set_filter("a/ e");
        assert_eq!(shown(&tree), ["a", "> inner", "  deep", " one"].map(fix));
        tree.set_filter("inner");
        assert_eq!(shown(&tree), ["a", "> inner"].map(fix));

        // Opening a folder shows all of it.
        tree.open_selected();
        assert_eq!(tree.filter(), None);
        assert_eq!(tree.selected_row().path, root().join("a/inner"));
        assert_eq!(
            shown(&tree),
            ["a", "> inner", "  deep", " one", "target", ".hidden", "Two"].map(fix)
        );
    }

    fn fix(line: &str) -> String {
        line.to_owned()
    }

    #[test]
    fn a_filter_finds_what_was_never_opened() {
        let mut tree = FileTree::new(root());
        tree.set_filter("deep");
        assert!(tree.needs_index());
        tree.set_index(contents().into_iter().collect());
        assert!(!tree.needs_index());
        tree.set_filter("deep");
        assert_eq!(tree.selected_row().path, root().join("a/inner/deep"));
        // It stays selected without the filter.
        tree.clear_filter();
        for (folder, entries) in contents() {
            tree.set_contents(folder, Some(entries));
        }
        assert_eq!(tree.selected_row().path, root().join("a/inner/deep"));
    }

    #[test]
    fn everything_in_a_folder_opens_as_it_loads() {
        let mut tree = FileTree::new(root());
        tree.open_all_in_selected();
        for (folder, entries) in contents() {
            tree.set_contents(folder, Some(entries));
        }
        assert_eq!(
            shown(&tree),
            ["a", " inner", "  deep", " one", "target", ".hidden", "Two"]
        );
        // What comes later stays closed.
        tree.set_contents(root().join("a/inner"), Some(vec![entry("later/")]));
        assert_eq!(tree.open_folders().len(), 3);

        select(&mut tree, "a/inner/later");
        tree.close_all();
        assert_eq!(shown(&tree), [">a", "target", ".hidden", "Two"]);
        select(&mut tree, "Two");
        tree.close_all();
        assert_eq!(tree.selected_row().path, root().join("Two"));

        // All of it is loaded this time, and a file stands for its folder.
        tree.reveal(&root().join("a/one"));
        tree.close_selected();
        assert_eq!(tree.selected_row().path, root().join("a"));
        tree.open_all_in_selected();
        assert!(tree.open_folders().contains(&root().join("a/inner")));
    }

    #[test]
    fn selection_goes_to_the_folder_around_it() {
        let mut tree = tree();
        tree.reveal(&root().join("a/inner/deep"));
        for path in ["a/inner", "a", "", ""] {
            tree.select_parent();
            assert_eq!(tree.selected_row().path, root().join(path));
        }
        assert_eq!(tree.rows().len(), 8, "nothing closed");
    }

    #[test]
    fn changed_files_are_found_in_closed_folders() {
        use git::Kind;
        let mut tree = tree();
        let changes = [
            ("a", Kind::Modified),
            ("a/inner", Kind::Modified),
            ("a/inner/deep", Kind::Modified),
            ("a/one", Kind::New),
            (".hidden", Kind::Deleted),
            ("Two", Kind::Modified),
        ];
        let changes = changes.map(|(path, kind)| {
            let is_staged = false;
            (root().join(path), git::Change { kind, is_staged })
        });
        let changes = git::Changes::from(changes);
        for path in ["a/inner/deep", "a/one", "Two"] {
            assert!(tree.select_change(&changes, Direction::Forward));
            assert_eq!(tree.selected_row().path, root().join(path));
        }
        assert!(!tree.select_change(&changes, Direction::Forward));
        for path in ["a/one", "a/inner/deep"] {
            assert!(tree.select_change(&changes, Direction::Backward));
            assert_eq!(tree.selected_row().path, root().join(path));
        }
        assert!(!tree.select_change(&changes, Direction::Backward));
    }

    #[test]
    fn an_unreadable_folder_closes() {
        let mut tree = tree();
        select(&mut tree, "a");
        tree.open_selected();
        tree.set_contents(root().join("a"), None);
        assert_eq!(shown(&tree), [">a", "target", ".hidden", "Two"]);
        assert_eq!(tree.open_folders().len(), 1);
    }
}
