//! Which vanished function stands in the working tree under another name.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ptr;

use contracts::ensures;

use super::function::Function;
use super::joins::{Claims, extended};
use super::matching::matched;
use super::multiset::Multiset;
use super::pairing::{Pair, said, state, texts};
use super::tables::fewer;

/// The renames, and the functions that are really gone.
#[derive(Debug, Default)]
pub(crate) struct Renames<'a> {
    pub(crate) pairs: Vec<Pair<'a>>,
    pub(crate) gone: Vec<&'a Function>,
}

/// Whether `new` holds every assertion of `old` as often as `old` does (INV-11).
pub(crate) fn holds_all_assertions(new: &Function, old: &Function) -> bool {
    let wanted = texts(old);
    wanted.shared(&texts(new)) == wanted.len()
}

/// Whether each new function holds the assertions of all it is said to stand for, and holds each as
/// often as they do together (INV-11).
pub(super) fn none_is_claimed_twice(pairs: &[Pair]) -> bool {
    pairs.iter().all(|pair| {
        let same = |other: &&Pair| ptr::eq(other.after, pair.after);
        let claims = pairs.iter().filter(same).map(|pair| pair.before);
        let claimed: Multiset<_> = claims.flat_map(said).collect();
        claimed.shared(&texts(pair.after)) == claimed.len()
    })
}

/// Whether none of the `gone` ones has its body, or all it asserts, in a new function that no rename
/// names.
pub(super) fn nobody_is_overlooked(gone: &[&Function], pairs: &[Pair], new: &[&Function]) -> bool {
    let claimed: BTreeSet<_> = pairs.iter().map(|pair| ptr::from_ref(pair.after)).collect();
    let free = new
        .iter()
        .filter(|new| !claimed.contains(&ptr::from_ref(**new)));
    let mut by_text: BTreeMap<&str, Vec<&Function>> = BTreeMap::new();
    let mut bodies: BTreeSet<&str> = BTreeSet::new();
    for function in free {
        bodies.insert(&function.body);
        for (text, _) in texts(function).counts() {
            by_text.entry(text).or_default().push(function);
        }
    }
    gone.iter().all(|old| match said(old).next() {
        None => old.body.is_empty() || !bodies.contains(old.body.as_str()),
        Some(first) => {
            let mut holders = by_text.get(first).into_iter().flatten();
            !holders.any(|new| holds_all_assertions(new, old))
        }
    })
}

/// A function and what it asserts.
struct Check<'a> {
    function: &'a Function,
    texts: Multiset<&'a str>,
}

struct Search<'a> {
    old: Vec<Check<'a>>,
    new: Vec<Check<'a>>,
}

/// Looks each vanished function up among the new ones (INV-1, INV-11). An equal body goes first. Then
/// as many of the others as possible get a new one each that holds all their assertions, and what is
/// left may join one whose other assertions nobody has claimed, for which others may have to go elsewhere.
#[ensures(ret.pairs.len() + ret.gone.len() == vanished.len())]
#[ensures(ret.pairs.iter().all(|pair| holds_all_assertions(pair.after, pair.before)))]
#[ensures(none_is_claimed_twice(&ret.pairs))]
#[ensures(nobody_is_overlooked(&ret.gone, &ret.pairs, new))]
pub(crate) fn find<'a>(vanished: &[&'a Function], new: &[&'a Function]) -> Renames<'a> {
    let checks = |functions: &[&'a Function]| functions.iter().copied().map(Check::from).collect();
    let search = Search {
        old: checks(vanished),
        new: checks(new),
    };
    let by_body = search.by_body();
    let fits = search.fits();
    let one_each = search.one_each(&by_body, &fits);
    renames(vanished, new, &search.with_joined(by_body, one_each, &fits))
}

fn renames<'a>(vanished: &[&'a Function], new: &[&'a Function], claims: &Claims) -> Renames<'a> {
    let mut renames = Renames::default();
    for (index, before) in vanished.iter().copied().enumerate() {
        match claims.get(&index) {
            Some(claimed) => renames.pairs.push(Pair {
                before,
                after: new[*claimed],
            }),
            None => renames.gone.push(before),
        }
    }
    renames
}

/// How much one new function speaks against being a certain old one; the least is the best.
type Distance = (bool, bool, Reverse<usize>, usize, usize);

/// Two that assert the same are told apart by their marks and their cases first. So whoever finds one that
/// loses neither gets it, before those come that only find another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    OnlyWhatKeepsAll,
    All,
}

impl Search<'_> {
    fn by_body(&self) -> Claims {
        let mut places: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (place, new) in self.new.iter().enumerate() {
            places.entry(&new.function.body).or_default().push(place);
        }
        places.remove("");
        let fits = self.old.iter().map(|old| {
            let same = places.get(old.function.body.as_str());
            let mut same = same.cloned().unwrap_or_default();
            // The contract stands outside the body, and can ask for less.
            same.retain(|place| self.new[*place].texts.contain(&old.texts));
            self.nearest_first(old, same)
        });
        self.matched(
            &(0..self.old.len()).collect::<Vec<_>>(),
            &fits.collect::<Vec<_>>(),
        )
    }

    /// For each vanished function the new ones that hold all it asserts, the nearest first. One without
    /// assertions has none, since it would fit any.
    fn fits(&self) -> Vec<Vec<usize>> {
        let mut holders: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (place, new) in self.new.iter().enumerate() {
            for (text, _) in new.texts.counts() {
                holders.entry(text).or_default().push(place);
            }
        }
        let of_old = |old: &Check| {
            let of_each = old.texts.counts().map(|(text, _)| holders.get(text));
            // One that nobody asserts has no holders at all.
            let of_each: Option<Vec<_>> = of_each.collect();
            let fewest = of_each.and_then(|all| all.into_iter().min_by_key(|one| one.len()));
            let mut places = fewest.cloned().unwrap_or_default();
            places.retain(|place| self.new[*place].texts.contain(&old.texts));
            self.nearest_first(old, places)
        };
        self.old.iter().map(of_old).collect()
    }

    /// The claims of those that have none by their body, and the places where nobody has one.
    fn one_each(&self, by_body: &Claims, fits: &[Vec<usize>]) -> Claims {
        let claimed: BTreeSet<_> = by_body.values().collect();
        let free = fits.iter().map(|places| {
            let free = places.iter().filter(|place| !claimed.contains(place));
            free.copied().collect::<Vec<_>>()
        });
        self.matched(&self.without(by_body), &free.collect::<Vec<_>>())
    }

    /// Gives as many of the vanished ones at `left` as possible one of the new ones that fit each.
    fn matched(&self, left: &[usize], fits: &[Vec<usize>]) -> Claims {
        let wishes = |round: &Round, asker: usize| {
            let old = &self.old[left[asker]];
            let fitting = fits[left[asker]].iter().copied();
            let is_wanted =
                |place: &usize| *round == Round::All || self.new[*place].keeps_all_of(old);
            fitting.filter(is_wanted).collect()
        };
        let places =
            matched(left.len(), &[Round::OnlyWhatKeepsAll, Round::All], wishes).into_iter();
        places.map(|(asker, place)| (left[asker], place)).collect()
    }

    /// The claims, with those of the functions that have none yet and find all they assert among what
    /// nobody has claimed or what others can do without.
    fn with_joined(&self, by_body: Claims, one_each: Claims, fits: &[Vec<usize>]) -> Claims {
        let fixed = by_body.keys().copied().collect();
        let claims = by_body.into_iter().chain(one_each).collect();
        extended(
            claims,
            &fixed,
            (&all_texts(&self.old), &all_texts(&self.new)),
            fits,
        )
    }

    /// The vanished functions that have no claim, those that assert most first: they fit the fewest.
    fn without(&self, claims: &Claims) -> Vec<usize> {
        let left = (0..self.old.len()).filter(|index| !claims.contains_key(index));
        let mut left: Vec<_> = left.collect();
        let size = |index: &usize| self.old[*index].texts.len();
        left.sort_by_key(|index| Reverse(size(index)));
        left
    }

    fn nearest_first(&self, old: &Check, mut places: Vec<usize>) -> Vec<usize> {
        places.sort_by_cached_key(|place| self.distance(old, *place));
        places
    }

    /// First come those with the same marks and all cases, of these the ones in the same file, then the ones that call
    /// most of the same functions, and then those with the fewest other assertions.
    fn distance(&self, old: &Check, place: usize) -> Distance {
        let new = &self.new[place];
        let shared_calls = new.function.calls.intersection(&old.function.calls);
        (
            !new.keeps_all_of(old),
            new.function.place.file != old.function.place.file,
            Reverse(shared_calls.count()),
            new.texts.len(),
            place,
        )
    }
}

impl Check<'_> {
    fn keeps_all_of(&self, old: &Self) -> bool {
        let pair = Pair {
            before: old.function,
            after: self.function,
        };
        state(self.function) == state(old.function) && fewer(pair).is_none()
    }
}

fn all_texts<'a>(checks: &[Check<'a>]) -> Vec<Multiset<&'a str>> {
    checks.iter().map(|one| one.texts.clone()).collect()
}

impl<'a> From<&'a Function> for Check<'a> {
    fn from(function: &'a Function) -> Self {
        Self {
            function,
            texts: texts(function),
        }
    }
}
