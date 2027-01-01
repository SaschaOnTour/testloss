//! What `#[requires(…)]`, `#[ensures(…)]` and `#[invariant(…)]` ask for, as `contracts`, `kani` and others have
//! them.

use proc_macro2::{Group, TokenStream};

use super::attributes::{Attribute, set};
use super::conjuncts::conjuncts;
use super::text::{as_written, normalised};
use crate::domain::condition::{Condition, DEBUG_ASSERTIONS, TEST};
use crate::domain::contract::{Clause, Duty};

/// The crate whose contracts only a proof looks at, and the name that is set for one.
const PROVER: &str = "kani";

/// The contract that these attributes and the invariants around make of a function that is `built` there,
/// each condition once and in an order of its own.
pub(super) fn contract(
    attributes: &[&Group],
    invariants: &[Clause],
    built: &Condition,
) -> Vec<Clause> {
    let own = set(attributes);
    let own = own.iter().flat_map(clauses);
    let all = invariants.iter().cloned().chain(own);
    // Where the function is not there, no condition is missing.
    let all = all.map(|one| Clause {
        there: one.there.or(built.clone().opposite()),
        ..one
    });
    let mut all: Vec<_> = all.collect();
    all.sort();
    all.dedup_by(|one, other| one.text == other.text);
    all
}

/// What of it the functions in an `impl` have to keep that the attributes stand above.
pub(super) fn of_each_method(attributes: &[&Group]) -> Vec<Clause> {
    let set = set(attributes);
    let mut clauses: Vec<_> = set.iter().flat_map(self::clauses).collect();
    clauses.retain(|clause| clause.duty == Duty::Both);
    clauses
}

fn clauses(attribute: &Attribute) -> Vec<Clause> {
    let name = attribute.written.name();
    let (kind, checked) = match name.split_once('_') {
        Some(("debug", kind)) => (kind, Condition::named(DEBUG_ASSERTIONS)),
        Some(("test", kind)) => (kind, Condition::named(TEST)),
        _ => (name.as_str(), Condition::ALWAYS),
    };
    let duty = match kind {
        "requires" => Duty::Caller,
        "ensures" => Duty::Function,
        "invariant" => Duty::Both,
        _ => return Vec::new(),
    };
    let path = attribute.written.path();
    let is_proof = path.first().is_some_and(|first| *first == PROVER);
    let (name, checked) = if is_proof {
        (format!("{PROVER}::{name}"), Condition::named(PROVER))
    } else {
        (name.clone(), checked)
    };
    let there = attribute.there.clone().and(checked);
    let under = |text: fn(TokenStream) -> String| {
        let conditions = attribute.under.iter().cloned().map(text);
        conditions.collect::<Vec<_>>().join(", ")
    };
    let (under, under_as_written) = (under(normalised), under(as_written));
    let written = |under: &str, condition: &str| match under {
        "" => format!("{name}({condition})"),
        under => format!("cfg_attr({under}, {name}({condition}))"),
    };
    let conditions = attribute.written.arguments().map(conjuncts);
    let clauses = conditions.into_iter().flatten().map(|condition| Clause {
        duty,
        there: there.clone(),
        text: written(&under, &condition.text),
        shown: written(&under_as_written, &condition.shown),
        condition: condition.text,
    });
    clauses.collect()
}
