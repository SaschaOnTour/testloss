//! What is certain about conditions and the branches they lead to. Every reader asks this in the same
//! way, so it stands here once. A condition is `Some` value where it has that one in every run, and
//! `None` where the run decides.

use contracts::{ensures, requires};

use super::function::Ignored;

/// Whether all of the parts hold.
#[ensures((ret == Some(true)) == parts.iter().all(|part| *part == Some(true)))]
#[ensures((ret == Some(false)) == parts.contains(&Some(false)))]
pub(crate) fn all(parts: &[Option<bool>]) -> Option<bool> {
    if parts.contains(&Some(false)) {
        Some(false)
    } else {
        parts
            .iter()
            .try_for_each(|part| part.map(|_| ()))
            .map(|()| true)
    }
}

/// Whether one of the parts holds.
#[ensures((ret == Some(true)) == parts.contains(&Some(true)))]
#[ensures((ret == Some(false)) == parts.iter().all(|part| *part == Some(false)))]
pub(crate) fn any(parts: &[Option<bool>]) -> Option<bool> {
    let opposite: Vec<_> = parts.iter().map(|part| part.map(|holds| !holds)).collect();
    all(&opposite).map(|holds| !holds)
}

/// How far a branch is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Branch {
    /// Its condition, which is asked where none before it held.
    pub(crate) condition: Ignored,
    pub(crate) body: Ignored,
}

/// How far each branch of an `if` is left out. An `else` is one whose condition always holds.
#[ensures(ret.len() == conditions.len())]
#[ensures(ret.iter().all(|branch| branch.condition <= branch.body))]
#[ensures(ret.iter().filter(|branch| branch.body == Ignored::Never).count() <= 1)]
#[ensures(ret.iter().zip(conditions).all(|(branch, holds)| *holds != Some(false) || branch.body == Ignored::Always))]
pub(crate) fn branches(conditions: &[Option<bool>]) -> Vec<Branch> {
    let mut condition = Ignored::Never;
    let branches = conditions.iter().map(|holds| {
        let branch = Branch {
            condition,
            body: condition.max(left_out_if(*holds, false)),
        };
        condition = condition.max(left_out_if(*holds, true));
        branch
    });
    branches.collect()
}

/// How far something is left out that does not run where the condition is `unwanted`.
fn left_out_if(condition: Option<bool>, unwanted: bool) -> Ignored {
    match condition {
        Some(holds) if holds == unwanted => Ignored::Always,
        Some(_) => Ignored::Never,
        None => Ignored::Sometimes,
    }
}

/// Whether nothing behind an `if` is ever reached: a branch is always taken, and each that can be
/// taken is `leaving`.
#[requires(conditions.len() == leaving.len())]
#[ensures(!ret || conditions.contains(&Some(true)))]
#[ensures(!ret || leaving.contains(&true))]
pub(crate) fn always_leaves(conditions: &[Option<bool>], leaving: &[bool]) -> bool {
    let branches = branches(conditions);
    let mut possible = branches.iter().zip(leaving);
    conditions.contains(&Some(true))
        && possible.all(|(branch, leaves)| *leaves || branch.body == Ignored::Always)
}
