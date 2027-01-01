//! A source file as the reader of its language sees it, and which files a test run takes in
//! (INV-13).

use std::collections::{BTreeMap, BTreeSet};

use contracts::ensures;

use super::condition::Condition;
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
    /// The same if a run begins at the file that takes it in, or that one is like such a file.
    pub(crate) places_from_root: Vec<String>,
    /// Whether what the other file takes in stands where it would if a run began there.
    pub(crate) is_like_a_root: bool,
    /// The builds in which it is taken in, and why it is left out of the others.
    pub(crate) when: Condition,
    pub(crate) because: String,
}

impl Part {
    /// Which of its places is meant, if the file that takes it in is a root, or is not.
    #[ensures(ret.is_none_or(|place| all.contains(place.as_str())))]
    fn place(&self, is_root: bool, all: &BTreeSet<&str>) -> Option<&String> {
        let places = if is_root {
            &self.places_from_root
        } else {
            &self.places
        };
        places.iter().find(|place| all.contains(place.as_str()))
    }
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

/// A way to a file: its path, and whether what it takes in is looked for as from a root.
pub(super) type Way = (String, bool);
/// The ways to files, each with how the file is left out on it.
pub(super) type ByWay = BTreeMap<Way, LeftOut>;

/// What the file takes in, each with how it is left out if the file itself is `left_out`. One that several of
/// its parts mean is there where any of them is.
#[ensures(source.parts.iter().filter_map(|part| part.place(is_root, all)).all(|place| ret.keys().any(|(file, _)| file == place)))]
#[ensures(ret.values().all(|one| one.ignored >= left_out.ignored))]
fn parts(source: &Source, is_root: bool, left_out: &LeftOut, all: &BTreeSet<&str>) -> ByWay {
    let meant = source.parts.iter().filter_map(|part| {
        let place = part.place(is_root, all)?;
        Some((place, part))
    });
    let meant: Vec<_> = meant.collect();
    let mut when: BTreeMap<&str, Vec<Condition>> = BTreeMap::new();
    for (place, part) in &meant {
        when.entry(place).or_default().push(part.when.clone());
    }
    let ignored = when
        .into_iter()
        .map(|(place, when)| (place, Condition::Any(when).leaves_out()));
    let ignored: BTreeMap<_, _> = ignored.collect();
    let ways = meant.into_iter().map(|(place, part)| {
        let own = LeftOut {
            ignored: ignored[place.as_str()],
            because: part.because.clone(),
        };
        let way = (place.clone(), part.is_like_a_root);
        (way, left_out.clone().or_worse(own))
    });
    ways.collect()
}

/// Whether everything that a file of `found` takes in is there too, and at least as well.
pub(super) fn is_complete(found: &ByWay, sources: &[Source]) -> bool {
    let by_path = by_path(sources);
    let all = by_path.keys().copied().collect();
    found.iter().all(|((file, is_root), left_out)| {
        let source = by_path.get(file.as_str());
        let parts = source.map_or(ByWay::new(), |one| parts(one, *is_root, left_out, &all));
        parts
            .iter()
            .all(|(way, left_out)| stands_as_well(found, way, left_out))
    })
}

#[ensures(sources.iter().all(|one| ret.contains_key(one.file.as_str())))]
fn by_path(sources: &[Source]) -> BTreeMap<&str, &Source> {
    let sources = sources.iter();
    sources.map(|one| (one.file.as_str(), one)).collect()
}

fn stands_as_well<K: Ord>(found: &BTreeMap<K, LeftOut>, file: &K, left_out: &LeftOut) -> bool {
    let known = found.get(file);
    known.is_some_and(|known| known.ignored <= left_out.ignored)
}

/// The ways from the roots to the files they take in, directly or through others.
#[ensures(is_complete(&ret, sources))]
#[ensures(roots.iter().all(|(file, root)| stands_as_well(&ret, &(file.clone(), true), root)))]
fn ways(sources: &[Source], roots: &ByFile) -> ByWay {
    let by_path = by_path(sources);
    let all = by_path.keys().copied().collect();
    let roots = roots.iter();
    let mut found: ByWay = roots
        .map(|(file, left_out)| ((file.clone(), true), left_out.clone()))
        .collect();
    let mut open: Vec<_> = found.clone().into_iter().collect();
    while let Some(((file, is_root), left_out)) = open.pop() {
        let source = by_path.get(file.as_str());
        let parts = source.map_or(ByWay::new(), |one| parts(one, is_root, &left_out, &all));
        for (way, left_out) in parts {
            if !stands_as_well(&found, &way, &left_out) {
                found.insert(way.clone(), left_out.clone());
                open.push((way, left_out));
            }
        }
    }
    found
}

/// What the roots take in, directly or through other files.
#[ensures(roots.iter().all(|(file, root)| stands_as_well(&ret, file, root)))]
pub(crate) fn taken_in(sources: &[Source], roots: &ByFile) -> ByFile {
    best(&ways(sources, roots))
}

/// Of several ways to a file the best one counts.
#[ensures(ways.iter().all(|((file, _), left_out)| stands_as_well(&ret, file, left_out)))]
#[ensures(ret.iter().all(|(file, left_out)| ways.iter().any(|((other, _), one)| other == file && one == left_out)))]
fn best(ways: &ByWay) -> ByFile {
    let mut found = ByFile::new();
    for ((file, _), left_out) in ways {
        if !stands_as_well(&found, file, left_out) {
            found.insert(file.clone(), left_out.clone());
        }
    }
    found
}
