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
    pub(crate) left_out: LeftOut,
}

/// The files, by path, that are left out of a normal run or not taken in at all.
pub(crate) type ByFile = BTreeMap<String, LeftOut>;

/// The functions of all files, each left out at least as its file is.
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

/// What the roots take in, directly or through other files. Of several ways to a file the best one
/// counts.
#[ensures(roots.iter().all(|(file, root)| ret.get(file).is_some_and(|r| r.ignored <= root.ignored)))]
pub(crate) fn taken_in(sources: &[Source], roots: &ByFile) -> ByFile {
    let by_path: BTreeMap<_, _> = sources.iter().map(|s| (s.file.as_str(), s)).collect();
    let mut found = roots.clone();
    let mut open: Vec<_> = roots.clone().into_iter().collect();
    while let Some((file, left_out)) = open.pop() {
        let parts = by_path.get(file.as_str()).map(|source| &source.parts);
        for part in parts.into_iter().flatten() {
            let place = part
                .places
                .iter()
                .find(|p| by_path.contains_key(p.as_str()));
            let left_out = left_out.clone().or_worse(part.left_out.clone());
            let is_better = |place: &&String| {
                let known = found.get(*place);
                known.is_none_or(|known| left_out.ignored < known.ignored)
            };
            if let Some(place) = place.filter(is_better) {
                found.insert(place.clone(), left_out.clone());
                open.push((place.clone(), left_out));
            }
        }
    }
    found
}
