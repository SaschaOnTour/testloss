//! The contracts held against every input up to a size. These tests claim nothing about a result
//! themselves: a broken contract ends them, and its text says which one it was. Where Kani cannot
//! follow, over maps and strings, this is what comes closest to a proof.

mod code;
mod files;
mod search;

use std::slice;

use super::{assertion, clause};
use crate::domain::compare::compare;
use crate::domain::condition::Condition;
use crate::domain::contract::Duty;
use crate::domain::finding::Counts;
use crate::domain::function::{Called, Function, Ignored, Often, Place, Says};
use crate::domain::language::Language;

const WAYS: [Ignored; 3] = [Ignored::Never, Ignored::Sometimes, Ignored::Always];

/// Every list of up to `longest` of the `items`, the empty one included.
pub(super) fn lists<T: Clone>(items: &[T], longest: usize) -> Vec<Vec<T>> {
    let mut all = vec![Vec::new()];
    let mut start = 0;
    for _ in 0..longest {
        let end = all.len();
        for index in start..end {
            for item in items {
                let mut longer = all[index].clone();
                longer.push(item.clone());
                all.push(longer);
            }
        }
        start = end;
    }
    all
}

/// Runs `check` on every two of the `items` and says on how many.
fn each_two<T>(items: &[T], check: impl Fn(&T, &T)) -> usize {
    for one in items {
        for other in items {
            check(one, other);
        }
    }
    items.len() * items.len()
}

/// A function whose body is what it asserts.
fn function(name: &str, is_test: bool, assertions: &[&str]) -> Function {
    Function {
        name: name.to_owned(),
        place: Place {
            file: name.to_owned(),
            line: 1,
        },
        is_test,
        has_test_attribute: is_test,
        assertions: assertions.iter().map(|text| assertion(text)).collect(),
        body: assertions.concat(),
        words: vec!["run".to_owned(), assertions.concat(), name.to_owned()],
        ..Function::default()
    }
}

#[test]
fn every_two_small_trees_keep_the_contracts_of_the_comparison() {
    let mut palette = Vec::new();
    for name in ["a", "b"] {
        for is_test in [true, false] {
            for assertions in [&[][..], &["x"], &["x", "y"]] {
                palette.push(function(name, is_test, assertions));
            }
        }
    }
    // The order of the functions decides nothing, so each tree comes once, and with what stands last
    // in front.
    let places: Vec<_> = (0..palette.len()).collect();
    let trees = lists(&places, 2).into_iter();
    let trees = trees.filter(|places| places.is_sorted_by(|one, other| one >= other));
    let trees: Vec<Vec<_>> = trees
        .map(|places| {
            places
                .into_iter()
                .map(|place| palette[place].clone())
                .collect()
        })
        .collect();
    let seen = each_two(&trees, |before, after| {
        let mut result = compare(before, after);
        for finding in &mut result.findings {
            finding.language = Some(Language::Rust);
        }
        let languages = [Language::Rust, Language::Shell];
        Counts::of(&result.findings, &result.renamed, languages);
    });
    assert_eq!(seen, 91 * 91);
}

/// Holds the contracts of the comparison for one function that is in both trees.
fn each_two_states(states: &[Function]) -> usize {
    each_two(states, |before, after| {
        compare(slice::from_ref(before), slice::from_ref(after));
    })
}

/// Each of the states once for each of the `ways` that `set` can make of it.
fn in_each_way<T: Copy>(
    states: &[Function],
    ways: &[T],
    set: impl Fn(&mut Function, T),
) -> Vec<Function> {
    let of_state = |state: &Function| {
        let changed = |way: &T| {
            let mut state = state.clone();
            set(&mut state, *way);
            state
        };
        ways.iter().map(changed).collect::<Vec<_>>()
    };
    states.iter().flat_map(of_state).collect()
}

#[test]
fn every_two_states_of_a_function_keep_the_contracts_of_its_losses() {
    use Says::{ThatAConditionHolds, WhatAHelperChecks, WhatAValueIs};
    let assertions = [
        &[][..],
        &[ThatAConditionHolds],
        &[WhatAValueIs],
        &[WhatAHelperChecks],
        &[WhatAValueIs, ThatAConditionHolds],
    ];
    let states = [true, false].map(|is_test| function("a", is_test, &["x", "y"]));
    let states = in_each_way(&states, &WAYS, |f, way| f.ignored = way);
    let states = in_each_way(
        &states,
        &[Often::Never, Often::Sometimes, Often::Always],
        |f, way| {
            f.should_panic = way;
        },
    );
    let states = in_each_way(&states, &assertions, |f, says| {
        f.assertions.truncate(says.len());
        for (assertion, says) in f.assertions.iter_mut().zip(says) {
            assertion.says = *says;
        }
    });
    assert_eq!(each_two_states(&states), 90 * 90);
}

#[test]
fn every_two_small_contracts_keep_the_contracts_of_what_became_weaker() {
    let mut clauses = Vec::new();
    for duty in [Duty::Caller, Duty::Function, Duty::Both] {
        for there in [Condition::ALWAYS, Condition::named("x")] {
            clauses.extend(["x", "y"].map(|one| clause(duty, one, there.clone())));
        }
    }
    let contracts = lists(&clauses, 2);
    let contracts: Vec<_> = contracts.iter().collect();
    let state = [function("a", false, &["x"])];
    let states = in_each_way(&state, &contracts, |f, one| f.contract.clone_from(one));
    assert_eq!(each_two_states(&states), 157 * 157);
}

#[test]
fn every_two_ways_to_be_run_keep_the_contracts_of_the_losses() {
    let states = [true, false].map(|is_test| function("a", is_test, &["x"]));
    let states = in_each_way(&states, &WAYS, |f, way| f.ignored = way);
    let states = in_each_way(&states, &WAYS, |f, way| f.left_out.ignored = way);
    let called = [Called::Unknown, Called::Yes, Called::No(String::new())];
    let called: Vec<_> = called.iter().collect();
    let states = in_each_way(&states, &called, |f, called| f.called.clone_from(called));
    assert_eq!(each_two_states(&states), 54 * 54);
}

#[test]
fn every_two_small_tables_keep_the_contracts_of_the_cases() {
    let states = [true, false].map(|is_test| function("a", is_test, &["x"]));
    let states = in_each_way(&states, &[0, 1, 2], |f, cases| f.cases = cases);
    let tables = lists(&["1".to_owned(), "2".to_owned()], 2);
    let tables: Vec<_> = tables.iter().collect();
    let states = in_each_way(&states, &tables, |f, rows| f.tables = vec![rows.clone()]);
    assert_eq!(each_two_states(&states), 42 * 42);
}
