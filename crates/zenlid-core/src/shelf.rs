//! An ordered list of file locations. It never touches the files themselves.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub path: String,
}

/// Newest first, without duplicates.
#[derive(Default)]
pub struct Shelf {
    items: Vec<Item>,
    last_id: u64,
}

fn same(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

impl Shelf {
    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        self.items.iter().map(|item| item.path.clone()).collect()
    }

    /// Puts paths in front in the given order. A known path moves and keeps its ID.
    pub fn add(&mut self, paths: impl IntoIterator<Item = String>, max: usize) {
        let mut added: Vec<Item> = Vec::new();
        for path in paths {
            if added.len() == max {
                break;
            }
            if path.is_empty() || added.iter().any(|item| same(&item.path, &path)) {
                continue;
            }
            let known = self.items.iter().position(|item| same(&item.path, &path));
            let id = if let Some(index) = known {
                self.items.remove(index).id
            } else {
                self.last_id += 1;
                self.last_id
            };
            added.push(Item { id, path });
        }
        added.append(&mut self.items);
        self.items = added;
        self.limit(max);
    }

    /// Drops the oldest items above the limit and returns whether there were any.
    pub fn limit(&mut self, max: usize) -> bool {
        let over = self.items.len() > max;
        self.items.truncate(max);
        over
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|item| item.id != id);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// Splits a location into its name and extension for display.
#[must_use]
pub fn label(path: &str, folder: bool) -> (&str, &str) {
    let name = path
        .trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, extension)) if !folder && !stem.is_empty() && !extension.is_empty() => {
            (stem, extension)
        }
        _ => (name, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(shelf: &mut Shelf, paths: &[&str]) {
        shelf.add(paths.iter().map(|p| (*p).to_string()), 4);
    }

    #[test]
    fn new_files_come_first_and_known_ones_move_without_duplicates() {
        let mut shelf = Shelf::default();
        add(&mut shelf, &["C:\\a.txt", "C:\\b.txt"]);
        let id = shelf.items()[1].id;
        add(&mut shelf, &["C:\\c.txt", "c:\\B.TXT", "C:\\c.txt", ""]);
        assert_eq!(shelf.paths(), ["C:\\c.txt", "c:\\B.TXT", "C:\\a.txt"]);
        assert_eq!(shelf.items()[1].id, id);
    }

    #[test]
    fn a_full_shelf_drops_the_oldest_and_never_reuses_an_id() {
        let mut shelf = Shelf::default();
        add(&mut shelf, &["1", "2", "3"]);
        add(&mut shelf, &["4", "5"]);
        assert_eq!(shelf.paths(), ["4", "5", "1", "2"]);
        add(&mut shelf, &["6", "7", "8", "9", "10"]);
        assert_eq!(shelf.paths(), ["6", "7", "8", "9"]);
        let last = shelf.items().iter().map(|item| item.id).max().unwrap();
        shelf.clear();
        add(&mut shelf, &["11"]);
        assert!(shelf.items()[0].id > last && shelf.get(last).is_none());
        assert!(!shelf.limit(1) && shelf.limit(0));
    }

    #[test]
    fn labels_keep_dots_in_folders_and_hidden_files() {
        for (path, folder, expected) in [
            (r"C:\work\notes.final.md", false, ("notes.final", "md")),
            (r"C:\work\v1.2", true, ("v1.2", "")),
            (r"C:\work\.gitignore", false, (".gitignore", "")),
            (r"\\server\share\pic.png", false, ("pic", "png")),
            (r"C:\work\folder\", true, ("folder", "")),
            (r"C:\", true, ("C:", "")),
            ("odd.", false, ("odd.", "")),
        ] {
            assert_eq!(label(path, folder), expected, "{path}");
        }
    }
}
