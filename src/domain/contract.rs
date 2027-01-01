//! What a function is held to by its `#[requires]`, `#[ensures]` and `#[invariant]`, and whether that became
//! less (INV-14). Which of two conditions asks for more cannot be told in general, so each that is gone is
//! named beside what came instead.

use std::collections::BTreeSet;

use contracts::ensures;
use serde::Serialize;

use super::condition::Condition;
use super::function::Function;
use super::pairing::{Pair, is_related};

/// Who has to see to a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Duty {
    /// `requires`
    Caller,
    /// `ensures`
    Function,
    /// `invariant`, which holds before and after.
    Both,
}

/// One condition of a contract. Of several that `&&` joins each is one by itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Clause {
    pub(crate) duty: Duty,
    /// The condition, without what formatting and comments change.
    pub(crate) condition: String,
    /// The builds in which it is checked.
    pub(crate) there: Condition,
    /// The attribute with this condition alone.
    pub(crate) text: String,
    /// The same as its author wrote it, for the report.
    pub(crate) shown: String,
}

/// What a contract asked for, and what it asks for instead or in addition.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Weakened {
    pub(crate) gone: Vec<String>,
    pub(crate) new: Vec<String>,
}

impl Clause {
    /// Whether the others say the same, and one of them does wherever this one is checked.
    fn is_kept_by(&self, others: &[Self]) -> bool {
        let same = others.iter().filter(|other| self.says_the_same_as(other));
        let there = same.map(|other| other.there.clone()).reduce(Condition::or);
        // Most of them did not change, and that is seen at once.
        there.is_some_and(|there| self.there == there || self.there.implies(&there))
    }

    fn says_the_same_as(&self, other: &Self) -> bool {
        (self.duty, &self.condition) == (other.duty, &other.condition)
    }
}

/// How the contract of a function that is still there became weaker: a condition is gone or no longer checked
/// wherever it was, or the function asks more of its callers.
#[ensures(ret.is_some() == asks_for_less(pair))]
#[ensures(ret.as_ref().is_none_or(|one| !one.gone.is_empty() || !one.new.is_empty()))]
#[ensures(ret.as_ref().is_none_or(|one| are_shown_in(&one.gone, pair.before) && are_shown_in(&one.new, pair.after)))]
pub(crate) fn weakened(pair: Pair) -> Option<Weakened> {
    let (before, after) = (&pair.before.contract, &pair.after.contract);
    let gone = before.iter().filter(|old| !old.is_kept_by(after));
    let gone: Vec<_> = gone.collect();
    let new = after
        .iter()
        .filter(|new| !before.iter().any(|old| old.text == new.text));
    (!gone.is_empty() || asks_more_of_callers(pair)).then(|| Weakened {
        gone: shown(gone),
        new: shown(new),
    })
}

/// Whether callers have a duty they did not have. That needs a function that they called before, and not only
/// another one of its name.
fn asks_more_of_callers(pair: Pair) -> bool {
    let demands = |function: &Function| -> BTreeSet<String> {
        let clauses = function.contract.iter();
        let clauses = clauses.filter(|one| one.duty == Duty::Caller);
        clauses.map(|one| one.condition.clone()).collect()
    };
    !demands(pair.after).is_subset(&demands(pair.before)) && is_the_same(pair)
}

fn shown<'c>(clauses: impl IntoIterator<Item = &'c Clause>) -> Vec<String> {
    let shown = clauses.into_iter().map(|clause| clause.shown.clone());
    shown.collect()
}

/// Whether the contract of the function has all of these.
pub(super) fn are_shown_in(conditions: &[String], function: &Function) -> bool {
    let shown: BTreeSet<_> = function.contract.iter().map(|one| &one.shown).collect();
    conditions.iter().all(|one| shown.contains(one))
}

/// Whether something is no longer checked wherever it was, or callers have a duty they had not.
pub(super) fn asks_for_less(pair: Pair) -> bool {
    let (before, after) = (&pair.before.contract, &pair.after.contract);
    before.iter().any(|one| !one.is_kept_by(after)) || asks_more_of_callers(pair)
}

/// Whether there is more to say so than the name: where it stands, its body, or what both check.
#[ensures(ret || pair.before.body != pair.after.body)]
#[ensures(ret || pair.before.place.file != pair.after.place.file || pair.before.modules != pair.after.modules)]
fn is_the_same(pair: Pair) -> bool {
    let place = |function: &Function| (function.place.file.clone(), function.modules.clone());
    place(pair.before) == place(pair.after) || is_related(pair)
}
