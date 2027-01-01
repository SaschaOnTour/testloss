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
    #[ensures(ret.is_none_or(|place| is_root && self.places_from_root.contains(place) || !is_root && self.places.contains(place)))]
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

/// For what it is asked whether a run takes a file in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum For {
    /// What stands in it. All ways to it count together.
    ItsFunctions,
    /// What it takes in itself. That is looked for as from a root on some ways, and on others is not.
    ItsParts { as_from_root: bool },
}

/// A file by its path, and for what it is there.
pub(super) type Use = (String, For);
/// How each is left out.
pub(super) type ByUse = BTreeMap<Use, LeftOut>;

/// What the file takes in, each with how it is left out if the file itself is `left_out`. One that several of
/// its parts mean is there where any of them is.
#[ensures(source.parts.iter().filter_map(|part| part.place(is_root, all)).all(|place| ret.contains_key(&(place.clone(), For::ItsFunctions))))]
#[ensures(ret.values().all(|one| one.ignored >= left_out.ignored))]
fn parts(source: &Source, is_root: bool, left_out: &LeftOut, all: &BTreeSet<&str>) -> ByUse {
    let mut meant: BTreeMap<Use, (Vec<Condition>, &str)> = BTreeMap::new();
    for part in &source.parts {
        let Some(place) = part.place(is_root, all) else {
            continue;
        };
        let mut is_meant_for = |what| {
            let (when, because) = meant.entry((place.clone(), what)).or_default();
            when.push(part.when.clone());
            *because = &part.because;
        };
        is_meant_for(For::ItsFunctions);
        is_meant_for(For::ItsParts {
            as_from_root: part.is_like_a_root,
        });
    }
    let uses = meant.into_iter().map(|(one, (when, because))| {
        let own = LeftOut {
            ignored: Condition::Any(when).leaves_out(),
            because: because.to_owned(),
        };
        (one, left_out.clone().or_worse(own))
    });
    uses.collect()
}

/// What a file of this use takes in.
fn taken_by(
    (file, what): &Use,
    left_out: &LeftOut,
    by_path: &BTreeMap<&str, &Source>,
    all: &BTreeSet<&str>,
) -> ByUse {
    match (what, by_path.get(file.as_str())) {
        (For::ItsParts { as_from_root }, Some(source)) => {
            parts(source, *as_from_root, left_out, all)
        }
        _ => ByUse::new(),
    }
}

/// Whether everything that a file of `found` takes in is there too, and at least as well.
pub(super) fn is_complete(found: &ByUse, sources: &[Source]) -> bool {
    let by_path = by_path(sources);
    let all = by_path.keys().copied().collect();
    found.iter().all(|(one, left_out)| {
        let parts = taken_by(one, left_out, &by_path, &all);
        parts
            .iter()
            .all(|(other, left_out)| stands_as_well(found, other, left_out))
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

/// The roots and what they take in, directly or through other files.
#[ensures(is_complete(&ret, sources))]
#[ensures(of_roots(roots).iter().all(|(one, root)| stands_as_well(&ret, one, root)))]
fn uses(sources: &[Source], roots: &ByFile) -> ByUse {
    let by_path = by_path(sources);
    let all = by_path.keys().copied().collect();
    let mut found = of_roots(roots);
    let mut open: Vec<_> = found.clone().into_iter().collect();
    while let Some((one, left_out)) = open.pop() {
        for (other, left_out) in taken_by(&one, &left_out, &by_path, &all) {
            if !stands_as_well(&found, &other, &left_out) {
                found.insert(other.clone(), left_out.clone());
                open.push((other, left_out));
            }
        }
    }
    found
}

fn of_roots(roots: &ByFile) -> ByUse {
    let as_from_root = true;
    let mut uses = ByUse::new();
    for (file, left_out) in roots {
        uses.insert((file.clone(), For::ItsFunctions), left_out.clone());
        uses.insert(
            (file.clone(), For::ItsParts { as_from_root }),
            left_out.clone(),
        );
    }
    uses
}

/// What the roots take in, directly or through other files.
#[ensures(roots.iter().all(|(file, root)| stands_as_well(&ret, file, root)))]
pub(crate) fn taken_in(sources: &[Source], roots: &ByFile) -> ByFile {
    for_functions(uses(sources, roots))
}

/// How the functions of each file are left out. No single way to it is better than all together.
#[ensures(old(uses.clone()).iter().all(|((file, _), left_out)| stands_as_well(&ret, file, left_out)))]
fn for_functions(uses: ByUse) -> ByFile {
    let of_functions = uses
        .into_iter()
        .filter(|((_, what), _)| *what == For::ItsFunctions);
    of_functions
        .map(|((file, _), left_out)| (file, left_out))
        .collect()
}
