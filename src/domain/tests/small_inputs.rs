//! The contracts held against every input up to a size. These tests claim nothing about a result
//! themselves: a broken contract ends them, and its text says which one it was. Where Kani cannot
//! follow, over maps and strings, this is what comes closest to a proof.

use std::slice;

use super::assertion;
use crate::domain::compare::compare;
use crate::domain::files::{File, data, snapshot_body, snapshots};
use crate::domain::finding::Counts;
use crate::domain::function::{Function, Ignored, LeftOut, Place, Says};
use crate::domain::language::Language;
use crate::domain::multiset::Multiset;
use crate::domain::source::{ByFile, Part, Source, functions, taken_in};

const WAYS: [Ignored; 3] = [Ignored::Never, Ignored::Sometimes, Ignored::Always];

/// Every list of up to `longest` of the `items`, the empty one included.
fn lists<T: Clone>(items: &[T], longest: usize) -> Vec<Vec<T>> {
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
    let trees = lists(&palette, 2);
    let seen = each_two(&trees, |before, after| {
        let mut result = compare(before, after);
        for finding in &mut result.findings {
            finding.language = Some(Language::Rust);
        }
        let languages = [Language::Rust, Language::Shell];
        Counts::of(&result.findings, &result.renamed, languages);
    });
    assert_eq!(seen, 157 * 157);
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
    let states = in_each_way(&states, &WAYS, |f, way| f.left_out.ignored = way);
    let states = in_each_way(&states, &[true, false], |f, way| f.should_panic = way);
    let states = in_each_way(&states, &assertions, |f, says| {
        f.assertions.truncate(says.len());
        for (assertion, says) in f.assertions.iter_mut().zip(says) {
            assertion.says = *says;
        }
    });
    assert_eq!(each_two_states(&states), 180 * 180);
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

#[test]
fn every_two_small_multisets_keep_their_contracts() {
    let items = ["a", "b", "c"];
    let seen = each_two(&lists(&items, 3), |one, other| {
        let mut one: Multiset = one.iter().copied().collect();
        let other_set: Multiset = other.iter().copied().collect();
        one.shared(&other_set);
        for item in other {
            one.remove(item);
        }
    });
    assert_eq!(seen, 40 * 40);
}

#[test]
fn every_small_text_keeps_the_contract_of_the_snapshot_header() {
    // The shortest header that is one has nine bytes.
    let texts = lists(b"-\na", 9);
    for text in &texts {
        snapshot_body(text);
    }
    assert_eq!(texts.len(), 29_524);
}

#[test]
fn every_two_small_folders_keep_the_contract_of_their_losses() {
    let mut folders = Vec::new();
    for contents in lists(&["", "x\n", "x\ny\n"], 3) {
        let files = contents.iter().zip(["a", "b", "c"]);
        folders.push(
            files
                .map(|(content, path)| File {
                    path: path.to_owned(),
                    content: content.as_bytes().to_vec(),
                })
                .collect::<Vec<_>>(),
        );
    }
    let seen = each_two(&folders, |before, after| {
        let before: Vec<_> = before.iter().collect();
        // The other way round too, so that the first files are not always the ones that stay.
        for after in [
            after.iter().collect::<Vec<_>>(),
            after.iter().skip(1).collect(),
        ] {
            snapshots(&before, &after);
            data(&before, &after);
        }
    });
    assert_eq!(seen, 40 * 40);
}

/// Three files, each of which takes in each other one always, under a condition, or not at all.
#[test]
fn every_way_three_files_take_each_other_in_keeps_the_contracts() {
    const FILES: [&str; 3] = ["a", "b", "c"];
    let left_out = |ignored| LeftOut {
        ignored,
        because: String::new(),
    };
    let ways = [None, Some(Ignored::Never), Some(Ignored::Sometimes)];
    let graphs: Vec<_> = lists(&ways, 6)
        .into_iter()
        .filter(|ways| ways.len() == 6)
        .collect();
    for graph in &graphs {
        let mut ways = graph.iter();
        let sources = FILES.map(|file| Source {
            file: file.to_owned(),
            functions: vec![function(file, true, &["x"])],
            parts: FILES
                .iter()
                .filter(|other| **other != file)
                .zip(&mut ways)
                .filter_map(|(other, way)| {
                    way.map(|ignored| Part {
                        places: vec!["none".to_owned(), (*other).to_owned()],
                        left_out: left_out(ignored),
                    })
                })
                .collect(),
        });
        for ignored in WAYS {
            for others in [&[][..], &[("b", Ignored::Never)], &[("c", Ignored::Always)]] {
                let roots = others.iter().copied().chain([("a", ignored)]);
                let roots: ByFile = roots
                    .map(|(file, ignored)| (file.to_owned(), left_out(ignored)))
                    .collect();
                functions(sources.to_vec(), &taken_in(&sources, &roots));
            }
        }
    }
    assert_eq!(graphs.len(), 729);
}
