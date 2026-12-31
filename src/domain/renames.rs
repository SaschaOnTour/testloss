//! Which vanished function stands in the working tree under another name.

use std::cmp::Reverse;

use contracts::ensures;

use super::function::Function;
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

/// A function of a new name, with those of its assertions no vanished function has claimed yet.
struct New<'a> {
    function: &'a Function,
    unclaimed: Multiset<'a>,
    body_claimed: bool,
}

/// Looks each vanished function up among the new ones. An equal body goes before equal assertions
/// (INV-1, INV-11).
#[ensures(ret.pairs.len() + ret.gone.len() == vanished.len())]
#[ensures(ret.pairs.iter().all(|pair| holds_all_assertions(pair.after, pair.before)))]
pub(crate) fn find<'a>(vanished: &[&'a Function], new: &[&'a Function]) -> Renames<'a> {
    let mut new: Vec<_> = new.iter().map(|function| New::from(*function)).collect();
    let mut renames = Renames::default();
    let rest = claim(vanished, &mut new, &mut renames.pairs, by_body);
    renames.gone = claim(&rest, &mut new, &mut renames.pairs, by_assertions);
    renames
}

/// Gives each function to the new one that `choose` picks, and returns those without one.
fn claim<'a>(
    vanished: &[&'a Function],
    new: &mut [New<'a>],
    pairs: &mut Vec<Pair<'a>>,
    choose: fn(&Function, &[New]) -> Option<usize>,
) -> Vec<&'a Function> {
    let mut rest = Vec::new();
    for before in vanished {
        match choose(before, new) {
            Some(index) => {
                new[index].give(before);
                pairs.push(Pair {
                    before,
                    after: new[index].function,
                });
            }
            None => rest.push(*before),
        }
    }
    rest
}

fn by_body(before: &Function, new: &[New]) -> Option<usize> {
    let fits =
        |n: &New| !n.body_claimed && !before.body.is_empty() && n.function.body == before.body;
    nearest(before, new, fits)
}

/// A function without assertions fits none here: that nothing is missing would hold for any.
fn by_assertions(before: &Function, new: &[New]) -> Option<usize> {
    let wanted = texts(before);
    let fits = |n: &New| wanted.len() > 0 && wanted.shared(&n.unclaimed) == wanted.len();
    nearest(before, new, fits)
}

/// Of those that fit one of the same file, of these the one that calls most of the same functions,
/// and then the one with the fewest other assertions.
fn nearest(before: &Function, new: &[New], fits: impl Fn(&New) -> bool) -> Option<usize> {
    let fitting = new.iter().enumerate().filter(|(_, n)| fits(n));
    let distance = |n: &New| {
        let elsewhere = n.function.place.file != before.place.file;
        let shared_calls = n.function.calls.intersection(&before.calls).count();
        (elsewhere, Reverse(shared_calls), n.unclaimed.len())
    };
    fitting.min_by_key(|(_, n)| distance(n)).map(|(i, _)| i)
}

impl<'a> From<&'a Function> for New<'a> {
    fn from(function: &'a Function) -> Self {
        Self {
            function,
            unclaimed: texts(function),
            body_claimed: false,
        }
    }
}

impl New<'_> {
    /// Marks what `before` stands for as claimed, so no second function can point at it.
    fn give(&mut self, before: &Function) {
        for assertion in &before.assertions {
            self.unclaimed.remove(assertion.text.as_str());
        }
        self.body_claimed = true;
    }
}
