//! Where the file of a `mod name;` or an `include!` stands.

use std::iter::once;

/// A `mod name;`
pub(super) struct Module<'a> {
    pub(super) file: &'a str,
    /// The folders of the inline modules around it, outermost first.
    pub(super) folders: &'a [String],
    pub(super) name: &'a str,
    /// The file that an attribute names. Then no other one is meant.
    pub(super) path: Option<&'a str>,
}

impl Module<'_> {
    /// Its places. Which folder is the right one is not always known, so the other one comes last.
    pub(super) fn places(&self) -> Vec<String> {
        let [beside, below] = self.folders();
        self.within([&below, &beside])
    }

    /// The same if a crate begins at the file: a module then stands beside it.
    pub(super) fn places_from_root(&self) -> Vec<String> {
        let [beside, below] = self.folders();
        self.within([&beside, &below])
    }

    /// The folders beside the file and below its name. Of `a/mod.rs` that is `a` both times.
    fn folders(&self) -> [String; 2] {
        let (folder, stem) = split(self.file);
        let below = Some(stem).filter(|stem| *stem != "mod");
        let below: String = below.iter().flat_map(|stem| [*stem, "/"]).collect();
        let inner = self.folders.iter().flat_map(|folder| [folder, "/"]);
        let inner: String = inner.collect();
        [String::new(), below].map(|below| format!("{folder}{below}{inner}"))
    }

    /// The places in these folders.
    fn within(&self, folders: [&str; 2]) -> Vec<String> {
        let places = match self.path {
            Some(path) => self.named(path, folders),
            None => self.usual(folders),
        };
        places.iter().map(|path| resolved(path)).collect()
    }

    /// Outside any inline module the path is seen from the file.
    fn named(&self, path: &str, folders: [&str; 2]) -> Vec<String> {
        let folder = self.folders.is_empty().then_some(split(self.file).0);
        let folders = folder.into_iter().chain(folders);
        folders.map(|folder| format!("{folder}{path}")).collect()
    }

    fn usual(&self, folders: [&str; 2]) -> Vec<String> {
        let places = folders.iter().flat_map(|folder| {
            let place = |ending: &str| format!("{folder}{}{ending}", self.name);
            once(place(".rs")).chain(once(place("/mod.rs")))
        });
        places.collect()
    }
}

/// The file at `path`, seen from the folder of `file`.
pub(super) fn beside(file: &str, path: &str) -> String {
    resolved(&format!("{}{path}", split(file).0))
}

/// The folder with its slash, and the name without its ending.
fn split(file: &str) -> (&str, &str) {
    let (folder, name) = file.split_at(file.rfind('/').map_or(0, |slash| slash + 1));
    (folder, name.strip_suffix(".rs").unwrap_or(name))
}

/// The path without `.` and `..`.
pub(super) fn resolved(path: &str) -> String {
    let mut folders = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                folders.pop();
            }
            part => folders.push(part),
        }
    }
    folders.join("/")
}
