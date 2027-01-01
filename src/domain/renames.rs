//! Which vanished function stands in the working tree under another name.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ptr;

use contracts::ensures;

use super::function::Function;
use super::matching::matched;
use super::multiset::Multiset;
use super::pairing::{Pair, texts};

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
        let claimed = claims.flat_map(|before| before.assertions.iter().map(|a| a.text.as_str()));
        let claimed: Multiset<_> = claimed.collect();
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
    gone.iter().all(|old| match old.assertions.first() {
        None => old.body.is_empty() || !bodies.contains(old.body.as_str()),
        Some(first) => {
            let mut holders = by_text.get(first.text.as_str()).into_iter().flatten();
            !holders.any(|new| holds_all_assertions(new, old))
        }
    })
}

/// A function and what it asserts.
struct Check<'a> {
    function: &'a Function,
    texts: Multiset<&'a str>,
}

/// The new function that each of the vanished ones became, by their places in the two lists.
type Claims = BTreeMap<usize, usize>;

struct Search<'a> {
    old: Vec<Check<'a>>,
    new: Vec<Check<'a>>,
}

/// Looks each vanished function up among the new ones (INV-1, INV-11). An equal body goes first. Then
/// as many of the others as possible get a new one each that holds all their assertions, and what is
/// left may join one whose other assertions nobody has claimed.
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
    let one_each = search.one_each(&by_body);
    let claims = by_body.into_iter().chain(one_each).collect();
    renames(vanished, new, &search.with_joined(claims))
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

impl Search<'_> {
    fn by_body(&self) -> Claims {
        let all: Vec<_> = (0..self.old.len()).collect();
        self.matched(&all, |old, _, new| new.has_body_of(old))
    }

    fn one_each(&self, by_body: &Claims) -> Claims {
        let claimed: BTreeSet<_> = by_body.values().collect();
        self.matched(&self.without(by_body), |_, place, _| {
            !claimed.contains(&place)
        })
    }

    /// Gives as many of the vanished ones at `left` as possible a new one each that holds all their
    /// assertions and `may` be theirs.
    fn matched(&self, left: &[usize], may: impl Fn(&Check, usize, &Check) -> bool) -> Claims {
        let wishes = |asker: usize| {
            let old = &self.old[left[asker]];
            self.nearest_first(old, |place, new| {
                may(old, place, new) && new.texts.contain(&old.texts)
            })
        };
        let places = matched(left.len(), wishes).into_iter();
        places.map(|(asker, place)| (left[asker], place)).collect()
    }

    /// The claims, with those of the functions that have none yet and find all they assert among what
    /// nobody has claimed.
    fn with_joined(&self, mut claims: Claims) -> Claims {
        let mut unclaimed: Vec<_> = self.new.iter().map(|new| new.texts.clone()).collect();
        for (old, place) in &claims {
            unclaimed[*place].take_out(&self.old[*old].texts);
        }
        for index in self.without(&claims) {
            let texts = &self.old[index].texts;
            let fitting =
                self.nearest_first(&self.old[index], |place, _| unclaimed[place].contain(texts));
            claims.extend(fitting.first().map(|place| {
                unclaimed[*place].take_out(texts);
                (index, *place)
            }));
        }
        claims
    }

    /// The vanished functions that have no claim, those that assert most first: they fit the fewest. One
    /// without assertions is left out, since it would fit any.
    fn without(&self, claims: &Claims) -> Vec<usize> {
        let size = |index: &usize| self.old[*index].texts.len();
        let left = (0..self.old.len()).filter(|index| !claims.contains_key(index));
        let mut left: Vec<_> = left.filter(|index| size(index) > 0).collect();
        left.sort_by_key(|index| Reverse(size(index)));
        left
    }

    /// The places of the new functions that fit: first those of the same file, of these the ones that
    /// call most of the same functions, and then those with the fewest other assertions.
    fn nearest_first(&self, old: &Check, fits: impl Fn(usize, &Check) -> bool) -> Vec<usize> {
        let fitting = self.new.iter().enumerate();
        let fitting = fitting.filter(|(place, new)| fits(*place, new));
        let mut places: Vec<_> = fitting
            .map(|(place, new)| {
                let is_elsewhere = new.function.place.file != old.function.place.file;
                let shared_calls = new.function.calls.intersection(&old.function.calls).count();
                (is_elsewhere, Reverse(shared_calls), new.texts.len(), place)
            })
            .collect();
        places.sort_unstable();
        places.into_iter().map(|(.., place)| place).collect()
    }
}

impl Check<'_> {
    fn has_body_of(&self, other: &Self) -> bool {
        let body = &self.function.body;
        !body.is_empty() && *body == other.function.body
    }
}

impl<'a> From<&'a Function> for Check<'a> {
    fn from(function: &'a Function) -> Self {
        Self {
            function,
            texts: texts(function),
        }
    }
}
