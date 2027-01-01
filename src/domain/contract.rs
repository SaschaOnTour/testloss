//! What a function is held to by its `#[requires]`, `#[ensures]` and `#[invariant]`, and whether that became
//! less (INV-14). Which of two conditions asks for more cannot be told in general, so each that is gone is
//! named beside what came instead.

use std::collections::BTreeSet;

use contracts::ensures;
use serde::Serialize;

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

/// Where a condition is checked, what covers others before them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Checked {
    Everywhere,
    /// Where debug assertions are, and so in tests as well.
    InDebugBuilds,
    InTests,
    /// In a proof, or under another condition of the build: nobody knows whether that is ever met.
    Where(String),
}

impl Checked {
    /// Whether all that is checked there is checked here too.
    #[ensures(ret || self != there && *self != Self::Everywhere)]
    #[ensures(!ret || self <= there, "no two places cover each other")]
    fn covers(&self, there: &Self) -> bool {
        match (self, there) {
            (Self::Everywhere, _) | (Self::InDebugBuilds, Self::InTests) => true,
            (here, there) => here == there,
        }
    }
}

/// One condition of a contract. Of several that `&&` joins each is one by itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Clause {
    pub(crate) duty: Duty,
    /// The condition, without what formatting and comments change.
    pub(crate) condition: String,
    pub(crate) checked: Checked,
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
    /// Whether the other one says the same and is checked wherever this one is.
    fn is_kept_by(&self, other: &Self) -> bool {
        self.says_the_same_as(other) && other.checked.covers(&self.checked)
    }

    fn says_the_same_as(&self, other: &Self) -> bool {
        (self.duty, &self.condition) == (other.duty, &other.condition)
    }
}

/// How the contract of a function that is still there became weaker: a condition is gone or no longer checked
/// wherever it was, or the function asks more of its callers. That needs a function that they called before, and not
/// only another one of its name.
#[ensures(ret.is_some() == asks_for_less(pair))]
#[ensures(ret.as_ref().is_none_or(|one| !one.gone.is_empty() || !one.new.is_empty()))]
#[ensures(ret.as_ref().is_none_or(|one| are_shown_in(&one.gone, pair.before) && are_shown_in(&one.new, pair.after)))]
pub(crate) fn weakened(pair: Pair) -> Option<Weakened> {
    let (before, after) = (&pair.before.contract, &pair.after.contract);
    let gone = before
        .iter()
        .filter(|old| !after.iter().any(|new| old.is_kept_by(new)));
    let gone: Vec<_> = gone.collect();
    let is_known = |new: &Clause| before.iter().any(|old| old.says_the_same_as(new));
    let mut demands = after.iter().filter(|new| new.duty == Duty::Caller);
    let asks_more = demands.any(|new| !is_known(new));
    let new = after
        .iter()
        .filter(|new| !before.iter().any(|old| old.text == new.text));
    (asks_more && is_the_same(pair) || !gone.is_empty()).then(|| Weakened {
        gone: shown(gone),
        new: shown(new),
    })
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
pub(super) fn asks_for_less(Pair { before, after }: Pair) -> bool {
    // Who has to see to what, as far as it is checked there.
    let checked = |contract: &[Clause], there: &Checked| -> BTreeSet<(Duty, String)> {
        let clauses = contract.iter().filter(|one| one.checked.covers(there));
        clauses
            .map(|one| (one.duty, one.condition.clone()))
            .collect()
    };
    let keeps_all = before.contract.iter().all(|one| {
        let there = &one.checked;
        checked(&before.contract, there).is_subset(&checked(&after.contract, there))
    });
    let demands = |function: &Function| -> BTreeSet<String> {
        let clauses = function
            .contract
            .iter()
            .filter(|one| one.duty == Duty::Caller);
        clauses.map(|one| one.condition.clone()).collect()
    };
    let asks_more = !demands(after).is_subset(&demands(before));
    !keeps_all || asks_more && is_the_same(Pair { before, after })
}

/// Whether there is more to say so than the name: where it stands, its body, or what both check.
#[ensures(ret || pair.before.body != pair.after.body)]
#[ensures(ret || pair.before.place.file != pair.after.place.file || pair.before.modules != pair.after.modules)]
fn is_the_same(pair: Pair) -> bool {
    let place = |function: &Function| (function.place.file.clone(), function.modules.clone());
    place(pair.before) == place(pair.after) || is_related(pair)
}
