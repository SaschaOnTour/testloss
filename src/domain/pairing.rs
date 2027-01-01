//! Which function of the older tree is which one of the working tree, among those of one name.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use contracts::ensures;

use super::function::{Called, Function, Ignored, Often};
use super::multiset::Multiset;

/// A function in both trees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair<'a> {
    pub(crate) before: &'a Function,
    pub(crate) after: &'a Function,
}

/// What pairing made of two lists.
#[derive(Debug, Default)]
pub(crate) struct Pairing<'a> {
    pub(crate) pairs: Vec<Pair<'a>>,
    pub(crate) only_before: Vec<&'a Function>,
    pub(crate) only_after: Vec<&'a Function>,
}

/// Whether two functions have the same test attribute, file, modules and owner; what comes first decides. A
/// suite's member and the test that calls it can have one name, hence the attribute.
#[derive(Clone, Copy)]
struct Alike([bool; 4]);

/// What two functions that are alike in some way have in common, with nothing for the other ways.
type Common<'a> = (
    Option<bool>,
    Option<&'a str>,
    Option<&'a [String]>,
    Option<&'a str>,
);

/// How a test is run: how far its marks and other files leave it out, whether nothing calls it, whether
/// it has to panic, and its cases.
pub(super) type State = (Ignored, Ignored, bool, Often, usize);

impl Alike {
    /// Every way of being alike, the best one first.
    fn ways() -> Vec<Self> {
        const BEST_FIRST: [bool; 2] = [true, false];
        // What it belongs to, by all of its type, by the name of that, or not at all.
        const BELONGS: [[bool; 2]; 3] = [[true, true], [true, false], [false, false]];
        let ways = BEST_FIRST.into_iter().flat_map(|test_attribute| {
            BEST_FIRST.into_iter().flat_map(move |file| {
                let belongs = BELONGS.into_iter();
                belongs.map(move |[modules, owner]| Self([test_attribute, file, modules, owner]))
            })
        });
        ways.collect()
    }

    fn has_same_attribute(self) -> bool {
        self.0[0]
    }

    fn has_same_place(self) -> bool {
        self.0[1] && self.0[2]
    }

    fn common(self, function: &Function) -> Common<'_> {
        let Self([test_attribute, file, modules, owner]) = self;
        (
            test_attribute.then_some(function.has_test_attribute),
            file.then_some(&function.place.file),
            modules.then_some(&function.modules),
            owner.then_some(&function.owner),
        )
    }
}

pub(super) fn state(function: &Function) -> State {
    (
        function.ignored,
        function.left_out.ignored,
        matches!(function.called, Called::No(_)),
        function.should_panic,
        function.cases,
    )
}

/// Pairs the functions of one name until one list is used up (INV-1), always the most alike first.
/// What has the same body is the old one wherever it stands (INV-11), and so is what holds all of its
/// assertions, unless that is a single one elsewhere: many tests have `assert!(result.is_ok())`. Of the
/// others, that one is the old one which stands in its place.
#[ensures(ret.pairs.len() + ret.only_before.len() == before.len())]
#[ensures(ret.pairs.len() + ret.only_after.len() == after.len())]
#[ensures(ret.only_before.is_empty() || ret.only_after.is_empty())]
#[ensures(ret.with_one_body() == bodies(before).shared(&bodies(after)))]
pub(crate) fn pair<'a>(before: &[&'a Function], after: &[&'a Function]) -> Pairing<'a> {
    let mut left = Left::of(before, after);
    left.pair_same_bodies();
    for alike in Alike::ways()
        .into_iter()
        .filter(|way| way.has_same_attribute())
    {
        let is_enough = |old: &Multiset<&str>| alike.has_same_place() || old.len() > 1;
        left.pair_sharing(alike, |old, new| is_enough(old) && new.contain(old));
    }
    for alike in Alike::ways() {
        left.pair_sharing(alike, |_, _| true);
        left.pair_alike(alike);
    }
    left.pairing()
}

/// Pairs only those that have the same body or share assertions.
#[ensures(ret.pairs.len() + ret.only_before.len() == before.len())]
#[ensures(ret.pairs.len() + ret.only_after.len() == after.len())]
#[ensures(ret.pairs.iter().all(|pair| is_related(*pair)))]
#[ensures(ret.with_one_body() == bodies(before).shared(&bodies(after)))]
#[ensures(all_texts(&ret.only_before).shared(&all_texts(&ret.only_after)) == 0)]
pub(crate) fn related<'a>(before: &[&'a Function], after: &[&'a Function]) -> Pairing<'a> {
    let mut left = Left::of(before, after);
    left.pair_same_bodies();
    for alike in Alike::ways() {
        left.pair_sharing(alike, |_, _| true);
    }
    left.pairing()
}

impl Pairing<'_> {
    /// How many pairs have the same body on both sides.
    fn with_one_body(&self) -> usize {
        let pairs = self.pairs.iter();
        pairs
            .filter(|pair| pair.before.body == pair.after.body)
            .count()
    }
}

fn bodies<'a>(functions: &[&'a Function]) -> Multiset<&'a str> {
    functions
        .iter()
        .map(|function| function.body.as_str())
        .collect()
}

fn all_texts<'a>(functions: &[&'a Function]) -> Multiset<&'a str> {
    functions
        .iter()
        .flat_map(|function| said(function))
        .collect()
}

pub(super) fn is_related(Pair { before, after }: Pair) -> bool {
    before.body == after.body || texts(before).shared(&texts(after)) > 0
}

/// The functions without a counterpart so far, each at its place in the list.
struct Left<'a> {
    before: Vec<Option<&'a Function>>,
    after: Vec<Option<&'a Function>>,
    pairs: Vec<Pair<'a>>,
}

/// Places in the two lists.
type Places = [Vec<usize>; 2];

impl<'a> Left<'a> {
    fn of(before: &[&'a Function], after: &[&'a Function]) -> Self {
        Self {
            before: before.iter().copied().map(Some).collect(),
            after: after.iter().copied().map(Some).collect(),
            pairs: Vec::new(),
        }
    }

    fn pairing(self) -> Pairing<'a> {
        Pairing {
            pairs: self.pairs,
            only_before: self.before.into_iter().flatten().collect(),
            only_after: self.after.into_iter().flatten().collect(),
        }
    }

    fn pair_same_bodies(&mut self) {
        for alike in Alike::ways() {
            let key = |function: &'a Function| (&function.body, alike.common(function));
            for group in self.groups(&self.all(), key) {
                self.pair_by_state(&group);
            }
        }
    }

    /// Of those that are alike in this way the ones that share the most assertions go first, as far as
    /// what the two assert `fits`.
    fn pair_sharing(
        &mut self,
        alike: Alike,
        fits: impl Fn(&Multiset<&str>, &Multiset<&str>) -> bool,
    ) {
        for group in self.groups(&self.all(), |function| alike.common(function)) {
            let asserted = |list: &[Option<&'a Function>], place: usize| list[place].map(texts);
            let mut sharing = self.sharing_assertions(&group);
            sharing.retain(|(b, a)| {
                let both = asserted(&self.before, *b).zip(asserted(&self.after, *a));
                both.is_some_and(|(old, new)| fits(&old, &new))
            });
            for (b, a) in sharing {
                self.take(b, a);
            }
        }
    }

    fn pair_alike(&mut self, alike: Alike) {
        for group in self.groups(&self.all(), |function| alike.common(function)) {
            self.pair_by_state(&group);
        }
    }

    /// Those that check the same in the same state go first, then those in the same state, and then the
    /// first in the lists.
    fn pair_by_state(&mut self, group: &Places) {
        for that_check_the_same in self.groups(group, |function| (texts(function), state(function)))
        {
            self.pair_in_order(&that_check_the_same);
        }
        for in_one_state in self.groups(group, state) {
            self.pair_in_order(&in_one_state);
        }
        self.pair_in_order(group);
    }

    fn all(&self) -> Places {
        [&self.before, &self.after].map(|list| (0..list.len()).collect())
    }

    /// Those of the `places` that have no counterpart so far, by what `key` says of them.
    fn groups<K: Ord>(&self, places: &Places, key: impl Fn(&'a Function) -> K) -> Vec<Places> {
        let mut groups: BTreeMap<K, Places> = BTreeMap::new();
        for (side, list) in [&self.before, &self.after].into_iter().enumerate() {
            for place in &places[side] {
                if let Some(function) = list[*place] {
                    groups.entry(key(function)).or_default()[side].push(*place);
                }
            }
        }
        groups.into_values().collect()
    }

    fn pair_in_order(&mut self, [before, after]: &Places) {
        let before = before.iter().filter(|b| self.before[**b].is_some());
        let after = after.iter().filter(|a| self.after[**a].is_some());
        let in_order: Vec<_> = before.zip(after).collect();
        for (b, a) in in_order {
            self.take(*b, *a);
        }
    }

    /// Those of a group that share assertions, the ones with the most of them first, and of equally good
    /// ones those in the same state.
    fn sharing_assertions(&self, [before, after]: &Places) -> Vec<(usize, usize)> {
        let holders = by_text(&self.after, after);
        let mut sharing = Vec::new();
        for (b, text, count) in asserted(&self.before, before) {
            for (a, others) in holders.get(text).into_iter().flatten() {
                sharing.push(((b, *a), count.min(*others)));
            }
        }
        let mut shared = BTreeMap::new();
        for (pair, count) in sharing {
            *shared.entry(pair).or_default() += count;
        }
        let state_at = |list: &[Option<&Function>], place: usize| list[place].map(state);
        let mut pairs: Vec<((usize, usize), usize)> = shared.into_iter().collect();
        // Stable, so the order of the lists stays among equally good ones.
        pairs.sort_by_key(|((b, a), shared)| {
            let is_other_state = state_at(&self.before, *b) != state_at(&self.after, *a);
            (Reverse(*shared), is_other_state)
        });
        pairs.into_iter().map(|(pair, _)| pair).collect()
    }

    /// Makes a pair of the two unless one of them has a counterpart already.
    fn take(&mut self, b: usize, a: usize) {
        if let (Some(before), Some(after)) = (self.before[b], self.after[a]) {
            self.pairs.push(Pair { before, after });
            (self.before[b], self.after[a]) = (None, None);
        }
    }
}

/// What the functions at these places assert: the place, the text and how often it is there.
fn asserted<'a>(list: &[Option<&'a Function>], places: &[usize]) -> Vec<(usize, &'a str, usize)> {
    let functions = places
        .iter()
        .filter_map(|place| Some((*place, list[*place]?)));
    let asserted = functions.flat_map(|(place, function)| {
        let texts = texts(function);
        let texts: Vec<_> = texts.counts().collect();
        texts
            .into_iter()
            .map(move |(text, count)| (place, text, count))
    });
    asserted.collect()
}

/// The places by what stands there, each with how often it does.
fn by_text<'a>(
    list: &[Option<&'a Function>],
    places: &[usize],
) -> BTreeMap<&'a str, Vec<(usize, usize)>> {
    let mut by_text: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (place, text, count) in asserted(list, places) {
        by_text.entry(text).or_default().push((place, count));
    }
    by_text
}

/// What the assertions of a function say, and the conditions of its contract.
pub(crate) fn texts(function: &Function) -> Multiset<&str> {
    said(function).collect()
}

/// The same one by one.
pub(super) fn said(function: &Function) -> impl Iterator<Item = &str> {
    let texts = function.assertions.iter().map(|a| a.text.as_str());
    let conditions = function.contract.iter().map(|one| one.text.as_str());
    texts.chain(conditions)
}
