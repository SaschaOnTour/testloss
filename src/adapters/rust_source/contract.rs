//! What `#[requires(…)]`, `#[ensures(…)]` and `#[invariant(…)]` ask for, as `contracts`, `kani` and others have
//! them.

use proc_macro2::{Group, TokenStream};

use super::attributes::{Attribute, set};
use super::conjuncts::conjuncts;
use super::text::{as_written, normalised};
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
    let (kind, checked) = match name.split_once('_') {
        Some(("debug", kind)) => (kind, Checked::InDebugBuilds),
        Some(("test", kind)) => (kind, Checked::InTests),
        _ => (name.as_str(), Checked::Everywhere),
    };
    let duty = match kind {
        "requires" => Duty::Caller,
        "ensures" => Duty::Function,
        "invariant" => Duty::Both,
        _ => return Vec::new(),
    };
    let path = attribute.written.path();
    let is_proof = path.first().is_some_and(|first| *first == PROVER);
    let name = if is_proof {
        format!("{PROVER}::{name}")
    } else {
        name
    };
    let under = |text: fn(TokenStream) -> String| {
        let conditions = attribute.under.iter().cloned().map(text);
        conditions.collect::<Vec<_>>().join(", ")
    };
    let (under, under_as_written) = (under(normalised), under(as_written));
    let checked = match (under.as_str(), checked) {
        _ if is_proof => None,
        ("", checked) => Some(checked),
        ("test", Checked::Everywhere) => Some(Checked::InTests),
        ("debug_assertions", Checked::Everywhere) => Some(Checked::InDebugBuilds),
        _ => None,
    };
    let checked = checked.unwrap_or_else(|| Checked::Where(format!("{name} {under}")));
    let written = |under: &str, condition: &str| match under {
        "" => format!("{name}({condition})"),
        under => format!("cfg_attr({under}, {name}({condition}))"),
    };
    let conditions = attribute.written.arguments().map(conjuncts);
    let clauses = conditions.into_iter().flatten().map(|condition| Clause {
        duty,
        checked: checked.clone(),
        text: written(&under, &condition.text),
        shown: written(&under_as_written, &condition.shown),
        condition: condition.text,
    });
    clauses.collect()
}
