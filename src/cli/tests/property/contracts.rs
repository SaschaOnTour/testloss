//! Contracts made at random and written in different ways, held against what they ask for (INV-14).

use std::collections::BTreeSet;

use proptest::prelude::*;

use super::super::support::Repo;
use super::config;

const KINDS: [&str; 3] = ["requires", "ensures", "invariant"];
const CONDITIONS: [&str; 6] = [
    "a",
    "x > 1",
    "v.iter().all(|y| b && *y)",
    "b || a && c",
    "!(a && b)",
    "if a && b { c } else { d }",
];

/// A kind and the conditions in one attribute of that kind, each with whether brackets stand around it.
type Attribute = (usize, Vec<(usize, bool)>);

fn contract() -> impl Strategy<Value = Vec<Attribute>> {
    let condition = (0..CONDITIONS.len(), any::<bool>());
    let conditions = prop::collection::vec(condition, 1..4);
    prop::collection::vec((0..KINDS.len(), conditions), 0..4)
}

/// The attributes, with the conditions joined by `&&` or by commas.
fn written(contract: &[Attribute], by_commas: bool) -> String {
    let attributes = contract.iter().map(|(kind, conditions)| {
        let conditions = conditions.iter().map(|(condition, in_brackets)| {
            let condition = CONDITIONS[*condition];
            // `a && b || c` is another condition than `a && (b || c)`.
            let needs_brackets = !by_commas && condition.contains("||");
            if *in_brackets || needs_brackets {
                format!("({condition})")
            } else {
                condition.to_owned()
            }
        });
        let by = if by_commas { ", " } else { " && " };
        let conditions = conditions.collect::<Vec<_>>().join(by);
        format!("#[{}({conditions})]\n", KINDS[*kind])
    });
    attributes.collect()
}

/// What is asked for, as kinds and conditions.
fn asked(contract: &[Attribute]) -> BTreeSet<(usize, usize)> {
    let all = contract.iter().flat_map(|(kind, conditions)| {
        conditions
            .iter()
            .map(move |(condition, _)| (*kind, *condition))
    });
    all.collect()
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_contract_is_weaker_where_a_condition_is_gone_or_a_duty_of_the_caller_is_new(
        before in contract(),
        after in contract(),
        by_commas in any::<(bool, bool)>(),
    ) {
        let (old, new) = (asked(&before), asked(&after));
        let asks_more = new.difference(&old).any(|(kind, _)| KINDS[*kind] == "requires");
        let is_weaker = !old.is_subset(&new) || asks_more;
        let file = |attributes: String| format!("{attributes}fn f() {{ x; }}\n");
        let before = file(written(&before, by_commas.0));
        let after = file(written(&after, by_commas.1));
        let found = Repo::changed(&[("a.rs", &before)], &[("a.rs", &after)]).findings_without_lines();
        // One that had a contract and has none is still there.
        let expected = is_weaker.then(|| "weaker_contract f a.rs new".to_owned());
        prop_assert_eq!(found, Vec::from_iter(expected), "{} {}", before, after);
    }
}
