//! The comparison without any language, and the contracts themselves.

mod choice;
mod condition;
mod contract;
mod contracts;
mod joins;
mod likeness;
mod matching;
mod pairing;
pub(super) mod plain;
mod reach;
mod renames;
mod small_inputs;
mod taken_in;

use super::compare::compare;
use super::condition::Condition;
use super::contract::{Clause, Duty};
use super::finding::{Count, Finding, Kind, Revision, Unit, all_fell};
use super::function::{Assertion, Function, Ignored, Often, Place, Says};
use super::losses::{Helpers, of_pair, vanished_test};
use super::multiset::Multiset;
use super::pairing::{Pair, pair};
use super::renames::holds_all_assertions;

fn assertion(text: &str) -> Assertion {
    Assertion {
        text: text.to_owned(),
        says: Says::WhatAValueIs,
    }
}

fn clause(duty: Duty, condition: &str, there: Condition) -> Clause {
    let text = format!("{duty:?} {there:?} {condition}");
    Clause {
        duty,
        condition: condition.to_owned(),
        there,
        shown: text.clone(),
        text,
    }
}

/// A test with an attribute at `file:line`.
fn test(name: &str, file: &str, line: usize, assertions: &[&str]) -> Function {
    Function {
        name: name.to_owned(),
        place: Place {
            file: file.to_owned(),
            line,
        },
        is_test: true,
        has_test_attribute: true,
        assertions: assertions.iter().map(|text| assertion(text)).collect(),
        body: format!("{file}{line}"),
        ..Function::default()
    }
}

/// Which line each function of the older tree is paired with.
fn lines(before: &[&Function], after: &[&Function]) -> Vec<(usize, usize)> {
    let pairs = pair(before, after).pairs.into_iter();
    let mut lines: Vec<_> = pairs
        .map(|p| (p.before.place.line, p.after.place.line))
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn an_equal_body_goes_before_an_equal_place() {
    let old = test("a", "a", 1, &[]);
    let same_place = test("a", "a", 2, &["x"]);
    let mut same_body = test("a", "b", 3, &[]);
    same_body.body.clone_from(&old.body);
    same_body.modules = vec!["m".to_owned()];
    same_body.has_test_attribute = false;
    assert_eq!(lines(&[&old], &[&same_place, &same_body]), [(1, 3)]);
}

#[test]
fn an_equal_attribute_goes_before_an_equal_file_and_that_before_equal_modules() {
    let old = test("a", "a", 1, &["x"]);
    let mut same_file = test("a", "a", 2, &["x"]);
    same_file.has_test_attribute = false;
    let mut same_attribute = test("a", "b", 3, &[]);
    same_attribute.modules = vec!["m".to_owned()];
    assert_eq!(lines(&[&old], &[&same_file, &same_attribute]), [(1, 3)]);
    let same_modules = test("a", "b", 4, &["x"]);
    same_file.has_test_attribute = true;
    same_file.modules = vec!["m".to_owned()];
    assert_eq!(lines(&[&old], &[&same_modules, &same_file]), [(1, 2)]);
}

#[test]
fn equal_modules_go_before_shared_assertions_and_these_decide_last() {
    let old = test("a", "a", 1, &["x", "y"]);
    let same_modules = test("a", "a", 2, &[]);
    let mut shared = test("a", "a", 3, &["x"]);
    shared.modules = vec!["m".to_owned()];
    assert_eq!(lines(&[&old], &[&shared, &same_modules]), [(1, 2)]);
    shared.modules.clear();
    assert_eq!(lines(&[&old], &[&same_modules, &shared]), [(1, 3)]);
}

#[test]
fn the_order_in_which_functions_are_read_decides_nothing() {
    let before = ["x", "y", "z"].map(|file| test("a", file, 1, &["same"]));
    let after = ["u", "v"].map(|file| test("a", file, 1, &["same"]));
    let turned = |functions: &[Function]| functions.iter().rev().cloned().collect::<Vec<_>>();
    let expected = compare(&before, &after);
    assert_eq!(expected.findings.len(), 1);
    assert_eq!(compare(&turned(&before), &turned(&after)), expected);
}

#[test]
fn a_function_can_lose_everything_at_once() {
    let before = Function {
        should_panic: Often::Always,
        ..test("a", "a", 1, &["x"])
    };
    let after = Function {
        is_test: false,
        has_test_attribute: false,
        ignored: Ignored::Always,
        ..test("a", "a", 1, &[])
    };
    let pair = Pair {
        before: &before,
        after: &after,
    };
    let kinds: Vec<_> = of_pair(pair, &Helpers::new())
        .iter()
        .map(|f| f.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            Kind::TestAttributeLost,
            Kind::TestIgnored,
            Kind::ShouldPanicLost,
            Kind::FewerAssertions
        ]
    );
}

#[test]
fn a_multiset_gives_each_thing_as_often_as_it_holds_it() {
    let mut set: Multiset<_> = ["a", "b", "a"].into_iter().collect();
    let taken = ["a", "a", "a", "c"].map(|item| set.remove(item));
    assert_eq!(taken, [true, true, false, false]);
    assert_eq!(set.len(), 1);
}

#[test]
#[should_panic(expected = "after < before")]
fn a_contract_is_checked_in_this_build() {
    vanished_test(&test("a", "a", 1, &[]), 1, 1);
}

#[test]
fn the_contracts_can_tell_right_from_wrong() {
    let count = |before, after| Finding {
        file: String::new(),
        line: None,
        kind: Kind::FewerAssertions,
        revision: Revision::New,
        language: None,
        role: None,
        name: None,
        count: Some(Count {
            unit: Unit::Assertions,
            before,
            after,
        }),
        new_helpers: Vec::new(),
        perhaps_now: None,
        contract: None,
        because: None,
    };
    assert!(all_fell(&[count(2, 1), count(1, 0)]));
    assert!(!all_fell(&[count(2, 1), count(1, 1)]));
    let [one, two] = [&["x"][..], &["x", "x"]].map(|assertions| test("a", "a", 1, assertions));
    assert!(holds_all_assertions(&two, &one));
    assert!(!holds_all_assertions(&one, &two));
}
