//! Which vanished function stands in the working tree under another name.
//!
//! What it asserts says so if no other check that is still there asserted all that. But many tests hold nothing
//! but `assert!(result.is_err())`, and any new one can hold that too. Of these only one with nearly the
//! same body is the old one. Another that holds the same is named beside the loss.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ptr;

use contracts::{ensures, test_ensures};

use super::function::Function;
use super::joins::{Claims, extended};
use super::likeness::Lexicon;
use super::matching::matched;
use super::multiset::Multiset;
use super::pairing::{Pair, said, state, texts};
use super::tables::fewer;

/// How much of a hundred words two bodies must have in common if what they assert does not say enough (ADR
/// 10).
const NEARLY_THE_SAME: usize = 90;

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

/// What some functions assert: of the older tree those that are still there.
pub(super) struct Known<'a> {
    by_text: BTreeMap<&'a str, Vec<&'a Function>>,
}

impl<'a> Known<'a> {
    pub(super) fn of(functions: &[&'a Function]) -> Self {
        let mut by_text: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for function in functions {
            for (text, _) in texts(function).counts() {
                by_text.entry(text).or_default().push(*function);
            }
        }
        Self { by_text }
    }

    /// Whether one of them asserts all that this one does, if that is anything.
    #[test_ensures(ret == (said(old).next().is_some() && self.by_text.values().flatten().any(|one| holds_all_assertions(one, old))))]
    fn hold_all_of(&self, old: &Function) -> bool {
        let of_each: Option<Vec<_>> = said(old).map(|text| self.by_text.get(text)).collect();
        let fewest = of_each.and_then(|all| all.into_iter().min_by_key(|one| one.len()));
        let mut holders = fewest.into_iter().flatten();
        holders.any(|holder| holds_all_assertions(holder, old))
    }
}

/// Whether none of the `gone` ones has its body, or all it asserts, in a new function that no rename
/// names, unless it takes more than that to know it again.
pub(super) fn nobody_is_overlooked(
    gone: &[&Function],
    pairs: &[Pair],
    new: &[&Function],
    known: &Known,
) -> bool {
    let claimed: BTreeSet<_> = pairs.iter().map(|pair| ptr::from_ref(pair.after)).collect();
    let free = new.iter().copied();
    let free: Vec<_> = free
        .filter(|new| !claimed.contains(&ptr::from_ref(*new)))
        .collect();
    let bodies: BTreeSet<&str> = free.iter().map(|new| new.body.as_str()).collect();
    let (lexicon, asserted) = (lexicon(&free), Known::of(&free));
    gone.iter().all(|old| {
        if said(old).next().is_none() {
            return old.body.is_empty() || !bodies.contains(old.body.as_str());
        }
        if !known.hold_all_of(old) {
            return !asserted.hold_all_of(old);
        }
        let alike = lexicon.alike(&old.body);
        !alike
            .iter()
            .any(|(_, place)| holds_all_assertions(free[*place], old))
    })
}

fn lexicon<'a>(functions: &[&'a Function]) -> Lexicon<'a> {
    let bodies = functions.iter().map(|function| function.body.as_str());
    Lexicon::of(&bodies.collect::<Vec<_>>(), NEARLY_THE_SAME)
}

/// A function and what it asserts.
struct Check<'a> {
    function: &'a Function,
    texts: Multiset<&'a str>,
}

struct Search<'a> {
    old: Vec<Check<'a>>,
    new: Vec<Check<'a>>,
    /// The new ones by what they assert.
    holders: BTreeMap<&'a str, Vec<usize>>,
}

/// Looks each vanished function up among the new ones (INV-1, INV-11). An equal body goes first. Then
/// as many of the others as possible get a new one each that holds all their assertions, and what is
/// left may join one whose other assertions nobody has claimed, for which others may have to go elsewhere.
/// `known` is what is asserted by others that are still there.
#[ensures(ret.pairs.len() + ret.gone.len() == vanished.len())]
#[ensures(ret.pairs.iter().all(|pair| holds_all_assertions(pair.after, pair.before)))]
#[ensures(none_is_claimed_twice(&ret.pairs))]
#[ensures(nobody_is_overlooked(&ret.gone, &ret.pairs, new, known))]
pub(super) fn find<'a>(
    vanished: &[&'a Function],
    new: &[&'a Function],
    known: &Known,
) -> Renames<'a> {
    let search = Search::among(vanished, new);
    let by_body = search.by_body();
    let fits = search.fits(known);
    let one_each = search.one_each(&by_body, &fits);
    renames(vanished, new, &search.with_joined(by_body, one_each, &fits))
}

/// For each function that is gone the nearest of the new ones that hold all it asserts. That it is the old
/// one is no more than a guess.
#[ensures(ret.len() == gone.len())]
#[ensures(ret.iter().zip(gone).all(|(new, old)| new.is_none_or(|new| holds_all_assertions(new, old))))]
#[test_ensures(ret.iter().zip(gone).all(|(now, old)| now.is_some() || said(old).next().is_none() || !new.iter().any(|new| holds_all_assertions(new, old))))]
pub(super) fn perhaps<'a>(
    gone: &[&'a Function],
    new: &[&'a Function],
) -> Vec<Option<&'a Function>> {
    let search = Search::among(gone, new);
    let nearest = search.old.iter().map(|old| {
        let holders = search.that_hold_all(old, search.sharing_an_assertion(old));
        let nearest = holders
            .into_iter()
            .min_by_key(|place| search.distance(old, *place));
        nearest.map(|place| new[place])
    });
    nearest.collect()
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

impl<'a> Search<'a> {
    fn among(old: &[&'a Function], new: &[&'a Function]) -> Self {
        let checks = |functions: &[&'a Function]| -> Vec<Check> {
            let functions = functions.iter().copied();
            functions.map(Check::from).collect()
        };
        let new = checks(new);
        let mut holders: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (place, check) in new.iter().enumerate() {
            for (text, _) in check.texts.counts() {
                holders.entry(text).or_default().push(place);
            }
        }
        Self {
            old: checks(old),
            new,
            holders,
        }
    }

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

    /// For each vanished function the new ones it may be called by now, the nearest first.
    fn fits(&self, known: &Known) -> Vec<Vec<usize>> {
        let new: Vec<_> = self.new.iter().map(|new| new.function).collect();
        let lexicon = lexicon(&new);
        let of_old = |old: &Check| {
            let places = if known.hold_all_of(old.function) {
                let alike = lexicon.alike(&old.function.body).into_iter();
                alike.map(|(_, place)| place).collect()
            } else {
                self.sharing_an_assertion(old)
            };
            self.nearest_first(old, self.that_hold_all(old, places))
        };
        self.old.iter().map(of_old).collect()
    }

    /// The new ones that hold the assertion of `old` that the fewest hold. One without assertions has none,
    /// since it would fit any.
    fn sharing_an_assertion(&self, old: &Check) -> Vec<usize> {
        let of_each = old.texts.counts().map(|(text, _)| self.holders.get(text));
        // One that nobody asserts has no holders at all.
        let of_each: Option<Vec<_>> = of_each.collect();
        let fewest = of_each.and_then(|all| all.into_iter().min_by_key(|one| one.len()));
        fewest.cloned().unwrap_or_default()
    }

    fn that_hold_all(&self, old: &Check, mut places: Vec<usize>) -> Vec<usize> {
        places.retain(|place| self.new[*place].texts.contain(&old.texts));
        places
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
