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

    /// The places in these folders. Outside any inline module a path is seen from the file alone.
    fn within(&self, folders: [&str; 2]) -> Vec<String> {
        match self.path {
            Some(path) if self.folders.is_empty() => vec![beside(self.file, path)],
            Some(path) => folders.map(|folder| joined(folder, path)).into(),
            None => self.usual(folders),
        }
    }

    fn usual(&self, folders: [&str; 2]) -> Vec<String> {
        let places = folders.iter().flat_map(|folder| {
            let place = |ending: &str| joined(folder, &format!("{}{ending}", self.name));
            once(place(".rs")).chain(once(place("/mod.rs")))
        });
        places.collect()
    }
}

/// The file at `path`, seen from the folder of `file`.
pub(super) fn beside(file: &str, path: &str) -> String {
    joined(split(file).0, path)
}

/// The folder with its slash, and the name without its ending.
fn split(file: &str) -> (&str, &str) {
    let (folder, name) = file.split_at(file.rfind('/').map_or(0, |slash| slash + 1));
    (folder, name.strip_suffix(".rs").unwrap_or(name))
}

/// What a file in `folder` names as `path`. One from the root of the disk stays as it is, and so does one
/// that leads out of the repository: neither is a file that is compared.
pub(super) fn joined(folder: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.to_owned()
    } else {
        resolved(&format!("{folder}{path}"))
    }
}

/// The path without `.`, doubled slashes, and each `..` with the folder before it.
fn resolved(path: &str) -> String {
    let mut folders = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if folders.last().is_some_and(|last| *last != "..") => {
                folders.pop();
            }
            part => folders.push(part),
        }
    }
    folders.join("/")
}
