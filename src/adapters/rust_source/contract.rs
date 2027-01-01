//! What `#[requires(…)]`, `#[ensures(…)]` and `#[invariant(…)]` ask for, as `contracts`, `kani` and others have
//! them.

use proc_macro2::Group;

use super::attributes::{Attribute, set};
use super::conjuncts::conjuncts;
use crate::domain::contract::{Checked, Clause, Duty};

/// The crate whose contracts only a proof looks at.
const PROVER: &str = "kani";

/// The contract that these attributes and the invariants around make, each condition once and in an order of
/// its own.
pub(super) fn contract(attributes: &[&Group], invariants: &[Clause]) -> Vec<Clause> {
    let own = set(attributes);
    let own = own.iter().flat_map(clauses);
    let mut all: Vec<_> = invariants.iter().cloned().chain(own).collect();
    all.sort();
    all.dedup_by(|one, other| one.text == other.text);
    all
}

/// What of it the functions in an `impl` have to keep that the attributes stand above.
pub(super) fn of_each_method(attributes: &[&Group]) -> Vec<Clause> {
    let mut clauses = contract(attributes, &[]);
    clauses.retain(|clause| clause.duty == Duty::Both);
    clauses
}

fn clauses(attribute: &Attribute) -> Vec<Clause> {
    let name = attribute.written.name();
    let (kind, by_name) = match name.split_once('_') {
        Some(("debug", kind)) => (kind, Checked::InSomeBuilds),
        Some(("test", kind)) => (kind, Checked::OnlyInTests),
        _ => (name.as_str(), Checked::Everywhere),
    };
    let duty = match kind {
        "requires" => Duty::Caller,
        "ensures" => Duty::Function,
        "invariant" => Duty::Both,
        _ => return Vec::new(),
    };
    let is_proof = attribute
        .written
        .path()
        .first()
        .is_some_and(|first| *first == PROVER);
    let prover = if is_proof { "kani::" } else { "" };
    let (before, behind) = if attribute.is_conditional {
        ("cfg_attr(…, ", ")")
    } else {
        ("", "")
    };
    let checked = if is_proof || attribute.is_conditional {
        by_name.max(Checked::InSomeBuilds)
    } else {
        by_name
    };
    let conditions = attribute.written.arguments().map(conjuncts);
    let with_attribute = |condition: &str| format!("{before}{prover}{name}({condition}){behind}");
    let clauses = conditions.into_iter().flatten().map(|condition| Clause {
        duty,
        checked,
        text: with_attribute(&condition.text),
        shown: with_attribute(&condition.shown),
        condition: condition.text,
    });
    clauses.collect()
}
