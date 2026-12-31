//! Which function of the older tree is which one of the working tree, among those of one name.

use contracts::ensures;

use super::function::Function;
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

/// How much speaks for two functions being the same one; what comes first decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Likeness {
    /// Whether they have the same body, test attribute, file and modules, in this order.
    same: [bool; 4],
    shared_assertions: usize,
}

/// Pairs the functions of one name, the most alike first, until one list is used up (INV-1).
#[ensures(ret.pairs.len() + ret.only_before.len() == before.len())]
#[ensures(ret.pairs.len() + ret.only_after.len() == after.len())]
#[ensures(ret.only_before.is_empty() || ret.only_after.is_empty())]
pub(crate) fn pair<'a>(before: &[&'a Function], after: &[&'a Function]) -> Pairing<'a> {
    let mut candidates = candidates(before, after);
    // Stable, so of equally good ones the first in the lists wins.
    candidates.sort_by_key(|(likeness, ..)| std::cmp::Reverse(*likeness));
    choose(before, after, &candidates)
}

fn candidates(before: &[&Function], after: &[&Function]) -> Vec<(Likeness, usize, usize)> {
    let indices = (0..before.len()).flat_map(|b| (0..after.len()).map(move |a| (b, a)));
    indices
        .map(|(b, a)| (likeness(before[b], after[a]), b, a))
        .collect()
}

fn likeness(before: &Function, after: &Function) -> Likeness {
    Likeness {
        same: [
            before.body == after.body,
            // A suite's member and the test that calls it can have one name.
            before.has_test_attribute == after.has_test_attribute,
            before.place.file == after.place.file,
            before.modules == after.modules,
        ],
        shared_assertions: texts(before).shared(&texts(after)),
    }
}

/// What the assertions of a function say.
pub(crate) fn texts(function: &Function) -> Multiset<'_> {
    let texts = function.assertions.iter().map(|a| a.text.as_str());
    texts.collect()
}

fn choose<'a>(
    before: &[&'a Function],
    after: &[&'a Function],
    candidates: &[(Likeness, usize, usize)],
) -> Pairing<'a> {
    let mut before: Vec<_> = before.iter().copied().map(Some).collect();
    let mut after: Vec<_> = after.iter().copied().map(Some).collect();
    let mut pairs = Vec::new();
    for &(_, b, a) in candidates {
        if let (Some(old), Some(new)) = (before[b], after[a]) {
            pairs.push(Pair {
                before: old,
                after: new,
            });
            (before[b], after[a]) = (None, None);
        }
    }
    Pairing {
        pairs,
        only_before: before.into_iter().flatten().collect(),
        only_after: after.into_iter().flatten().collect(),
    }
}
