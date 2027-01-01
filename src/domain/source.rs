//! A source file as the reader of its language sees it, and which files a test run takes in
//! (INV-13).

use std::collections::BTreeMap;

use contracts::ensures;

use super::function::{Function, LeftOut};

/// What a file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) file: String,
    pub(crate) functions: Vec<Function>,
    pub(crate) parts: Vec<Part>,
}

/// Another file that this one takes in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    /// Where it may stand; the first of these that is there is meant.
    pub(crate) places: Vec<String>,
    /// The same if a run begins at the file that takes it in.
    pub(crate) places_from_root: Vec<String>,
    pub(crate) left_out: LeftOut,
}

/// The files, by path, that are left out of a normal run or not taken in at all.
pub(crate) type ByFile = BTreeMap<String, LeftOut>;

/// The functions of all files, each left out at least as its file is.
#[ensures(ret.len() == old(sources.iter().map(|source| source.functions.len()).sum::<usize>()))]
#[ensures(ret.iter().all(|f| files.get(&f.place.file).is_none_or(|file| f.left_out.ignored >= file.ignored)))]
pub(crate) fn functions(sources: Vec<Source>, files: &ByFile) -> Vec<Function> {
    let of_file = |source: Source| {
        let of_file = files.get(&source.file).cloned().unwrap_or_default();
        let functions = source.functions.into_iter();
        functions.map(move |function| Function {
            left_out: function.left_out.clone().or_worse(of_file.clone()),
            ..function
        })
    };
    sources.into_iter().flat_map(of_file).collect()
}

/// The files by path, and which of them a part means.
struct Files<'a> {
    sources: BTreeMap<&'a str, &'a Source>,
    roots: &'a ByFile,
}

impl<'a> Files<'a> {
    fn new(sources: &'a [Source], roots: &'a ByFile) -> Self {
        Self {
            sources: sources.iter().map(|s| (s.file.as_str(), s)).collect(),
            roots,
        }
    }

    /// What `file` takes in, each with how it is left out if the file itself is `left_out`.
    fn parts(&self, file: &str, left_out: &LeftOut) -> Vec<(&'a str, LeftOut)> {
        let parts = self.sources.get(file).map(|source| &source.parts);
        let is_root = self.roots.contains_key(file);
        let place = |part: &'a Part| {
            let places = if is_root {
                &part.places_from_root
            } else {
                &part.places
            };
            let mut places = places.iter().map(String::as_str);
            let place = places.find(|place| self.sources.contains_key(place))?;
            Some((place, left_out.clone().or_worse(part.left_out.clone())))
        };
        parts.into_iter().flatten().filter_map(place).collect()
    }
}

/// Whether everything that a file of `found` takes in is there too, and at least as well.
pub(super) fn is_complete(found: &ByFile, sources: &[Source], roots: &ByFile) -> bool {
    let files = Files::new(sources, roots);
    let mut parts = found
        .iter()
        .flat_map(|(file, root)| files.parts(file, root));
    parts.all(|(place, left_out)| stands_as_well(found, place, &left_out))
}

fn stands_as_well(found: &ByFile, file: &str, left_out: &LeftOut) -> bool {
    let known = found.get(file);
    known.is_some_and(|known| known.ignored <= left_out.ignored)
}

/// What the roots take in, directly or through other files. Of several ways to a file the best one
/// counts.
#[ensures(roots.iter().all(|(file, root)| stands_as_well(&ret, file, root)))]
#[ensures(is_complete(&ret, sources, roots))]
pub(crate) fn taken_in(sources: &[Source], roots: &ByFile) -> ByFile {
    let files = Files::new(sources, roots);
    let mut found = roots.clone();
    let mut open: Vec<_> = roots.clone().into_iter().collect();
    while let Some((file, left_out)) = open.pop() {
        for (place, left_out) in files.parts(&file, &left_out) {
            if !stands_as_well(&found, place, &left_out) {
                found.insert(place.to_owned(), left_out.clone());
                open.push((place.to_owned(), left_out));
            }
        }
    }
    found
}
