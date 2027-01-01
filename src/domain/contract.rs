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

/// Where a condition is checked. The order is the comparison: more is worse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Checked {
    Everywhere,
    /// Only with debug assertions, in a proof, or under a condition of the build.
    InSomeBuilds,
    OnlyInTests,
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
        self.says_the_same_as(other) && other.checked <= self.checked
    }

    fn says_the_same_as(&self, other: &Self) -> bool {
        (self.duty, &self.condition) == (other.duty, &other.condition)
    }
}

/// How the contract of a function that is still there became weaker: a condition is gone or checked in fewer
/// builds, or the function asks more of its callers. That needs a function that they called before, and not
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

/// Whether some of what was checked is checked nowhere or in fewer builds, or callers have a duty they had not.
pub(super) fn asks_for_less(Pair { before, after }: Pair) -> bool {
    // The conditions that are checked up to there, as who has to see to them and what they say.
    let checked = |contract: &[Clause], up_to: Checked| -> BTreeSet<(Duty, String)> {
        let clauses = contract.iter().filter(|clause| clause.checked <= up_to);
        clauses
            .map(|clause| (clause.duty, clause.condition.clone()))
            .collect()
    };
    let all_before = checked(&before.contract, Checked::OnlyInTests);
    let mut all_after = checked(&after.contract, Checked::OnlyInTests).into_iter();
    let asks_more = all_after.any(|one| one.0 == Duty::Caller && !all_before.contains(&one));
    let keeps_all = before
        .contract
        .iter()
        .map(|clause| clause.checked)
        .all(|up_to| checked(&before.contract, up_to).is_subset(&checked(&after.contract, up_to)));
    !keeps_all || asks_more && is_the_same(Pair { before, after })
}

/// Whether there is more to say so than the name: where it stands, its body, or what both check.
fn is_the_same(pair: Pair) -> bool {
    let place = |function: &Function| (function.place.file.clone(), function.modules.clone());
    place(pair.before) == place(pair.after) || is_related(pair)
}
