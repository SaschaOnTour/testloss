//! What the contracts ask, held against right and wrong results. A contract that has become too
//! weak to tell them apart fails here.

use std::slice;

use super::taken_in::left_out;
use super::{clause, test};
use crate::domain::compare::{Comparison, accounts_for_all_gone, compare};
use crate::domain::condition::Condition;
use crate::domain::contract::Duty;
use crate::domain::files::{File, all_bodies_stand, all_lines_stand, is_header, snapshot_body};
use crate::domain::finding::{Kind, adds_up};
use crate::domain::function::{Function, Ignored, Often, Says};
use crate::domain::language::Language;
use crate::domain::losses::{Helpers, names_what_became_weaker, of_pair};
use crate::domain::multiset::Multiset;
use crate::domain::pairing::Pair;
use crate::domain::renames::{Known, nobody_is_overlooked};

#[test]
fn only_a_whole_header_is_cut_off_a_snapshot() {
    let whole = b"---\nsource: a.rs\n---\nbody";
    assert_eq!(snapshot_body(whole), b"body");
    assert!(is_header(b""));
    assert!(is_header(b"---\nsource: a.rs\n---\n"));
    for wrong in [
        &b"---\nsource: a.rs\n---"[..],
        b"a\n---\n",
        b"---\na",
        b"a",
        b"---\na: b\n---\n",
    ] {
        assert!(!is_header(wrong), "{}", String::from_utf8_lossy(wrong));
    }
}

#[test]
fn a_multiset_holds_what_is_there_and_not_yet_taken_out() {
    let mut set: Multiset<_> = ["a"].into_iter().collect();
    assert!(set.holds("a"));
    assert!(!set.holds("b"));
    set.remove("a");
    assert!(!set.holds("a"));
}

/// One way in which a function can become weaker, and what the loss is called.
type Weakening = (Kind, fn(&mut Function));

const WEAKENINGS: [Weakening; 7] = [
    (Kind::TestAttributeLost, |f| f.is_test = false),
    (Kind::TestIgnored, |f| f.ignored = Ignored::Sometimes),
    (Kind::TestIgnored, |f| {
        f.left_out = left_out(Ignored::Always);
    }),
    (Kind::ShouldPanicLost, |f| f.should_panic = Often::Never),
    (Kind::FewerAssertions, |f| f.assertions.truncate(1)),
    (Kind::WeakerAssertions, |f| {
        f.assertions[0].says = Says::ThatAConditionHolds;
    }),
    (Kind::WeakerContract, |f| f.contract.clear()),
];

#[test]
fn whatever_became_weaker_is_named_or_the_result_is_wrong() {
    let before = Function {
        should_panic: Often::Always,
        contract: vec![clause(Duty::Function, "x", Condition::ALWAYS)],
        ..test("a", "a", 1, &["x", "y"])
    };
    for (kind, weaken) in WEAKENINGS {
        let mut after = before.clone();
        weaken(&mut after);
        let pair = |before, after| Pair { before, after };
        let changed = pair(&before, &after);
        let mut losses = of_pair(changed, &Helpers::new());
        assert_eq!(losses.len(), 1, "{kind:?}");
        assert!(names_what_became_weaker(changed, &losses), "{kind:?}");
        assert!(!names_what_became_weaker(changed, &[]), "{kind:?}");
        // Another finding does not stand for the one that is missing.
        losses[0].kind = Kind::DataDeleted;
        assert!(!names_what_became_weaker(changed, &losses), "{kind:?}");
        let turned = pair(&after, &before);
        assert!(names_what_became_weaker(turned, &[]), "{kind:?}");
    }
}

#[test]
fn a_comparison_that_a_helper_took_over_need_not_be_named() {
    let before = test("a", "a", 1, &["x"]);
    let mut after = before.clone();
    after.assertions[0].says = Says::WhatAHelperChecks;
    let pair = Pair {
        before: &before,
        after: &after,
    };
    assert!(names_what_became_weaker(pair, &[]));
}

#[test]
fn a_snapshot_stands_where_its_body_does() {
    let file = |path: &str, content: &str| File {
        path: path.to_owned(),
        content: content.as_bytes().to_vec(),
    };
    let old = file("a", "---\nsource: a.rs\n---\nbody");
    let moved = file("b", "---\nsource: b.rs\n---\nbody");
    let other = file("a", "---\nsource: a.rs\n---\nother");
    assert!(all_bodies_stand(&[&old], &[&other, &moved]));
    assert!(!all_bodies_stand(&[&old], &[&other]));
    assert!(!all_bodies_stand(&[&old, &other], &[&moved]));
    assert!(all_bodies_stand(&[], &[]));
}

#[test]
fn a_check_whose_name_is_gone_is_accounted_for() {
    let [gone, kept] = ["gone", "kept"].map(|name| test(name, "a", 1, &["x"]));
    let helper = Function {
        is_test: false,
        assertions: Vec::new(),
        ..test("helper", "a", 1, &[])
    };
    let before = [gone, kept.clone(), helper];
    let after = [kept];
    let nothing = Comparison::default();
    assert!(!accounts_for_all_gone(&before, &after, &nothing));
    assert!(accounts_for_all_gone(&before[1..], &after, &nothing));
    let vanished = compare(&before, &after);
    assert!(accounts_for_all_gone(&before, &after, &vanished));
    let mut renamed = after.to_vec();
    renamed.push(test("new", "a", 1, &["x"]));
    let renamed = compare(&before, &renamed);
    assert_eq!(renamed.renamed.len(), 1);
    assert!(accounts_for_all_gone(&before, &after, &renamed));
}

#[test]
fn one_that_is_left_or_reported_does_not_account_for_two() {
    let [one, two, three] = [1, 2, 3].map(|line| test("a", "a", line, &["x"]));
    let plain = Function {
        is_test: false,
        ..test("a", "a", 4, &[])
    };
    let before = [one, two, three];
    let right = compare(&before, slice::from_ref(&plain));
    assert!(accounts_for_all_gone(
        &before,
        slice::from_ref(&plain),
        &right
    ));
    // Another loss of the same function is not that it is gone.
    let mut wrong = right.clone();
    wrong.findings.retain(|f| f.kind == Kind::TestVanished);
    assert_eq!(wrong.findings.len(), 2);
    assert!(accounts_for_all_gone(
        &before,
        slice::from_ref(&plain),
        &wrong
    ));
    wrong.findings[0].kind = Kind::TestIgnored;
    assert!(!accounts_for_all_gone(
        &before,
        slice::from_ref(&plain),
        &wrong
    ));
    wrong.findings.remove(0);
    assert!(!accounts_for_all_gone(
        &before,
        slice::from_ref(&plain),
        &wrong
    ));
}

#[test]
fn the_counts_of_a_language_are_those_of_its_findings_alone() {
    let mut findings = compare(&[test("a", "a", 1, &[])], &[]).findings;
    findings[0].language = Some(Language::Rust);
    let counts = |of_kind| [(Kind::TestVanished, of_kind), (Kind::DataDeleted, 0)].into();
    assert!(adds_up(&counts(1), Language::Rust, &findings));
    assert!(!adds_up(&counts(0), Language::Rust, &findings));
    assert!(!adds_up(&counts(1), Language::Shell, &findings));
    assert!(adds_up(&counts(0), Language::Shell, &findings));
}

#[test]
fn a_line_stands_in_whichever_text_it_is() {
    let file = |content: &str| File {
        path: "a".to_owned(),
        content: content.as_bytes().to_vec(),
    };
    let old = file("x\ny\n");
    for (new, expected) in [
        ("x\ny\n", true),
        ("y\r\n\nx", true),
        ("x\n", false),
        ("xy\n", false),
        ("x\ny\n\0", false),
        ("", false),
    ] {
        assert_eq!(all_lines_stand(&[&old], &[&file(new)]), expected, "{new:?}");
    }
    assert!(all_lines_stand(&[&old], &[&file("x"), &file("y")]));
    // What is no text has no lines, and an empty one has none that could be lost.
    assert!(all_lines_stand(&[&file("x\0"), &file("\n")], &[]));
}

#[test]
fn whoever_stands_in_a_free_new_function_was_overlooked() {
    let with = |body: &str, assertions: &[&str]| Function {
        body: body.to_owned(),
        ..test("a", "a", 1, assertions)
    };
    let old = with("old", &["x", "y"]);
    let known = Known::of(&[]);
    for (new, expected) in [
        (with("new", &["x", "y", "z"]), false),
        (with("new", &["x"]), true),
        (with("new", &["y", "y"]), true),
        (with("old", &[]), true),
    ] {
        assert_eq!(
            nobody_is_overlooked(&[&old], &[], &[&new], &known),
            expected,
            "{new:?}"
        );
        let pair = Pair {
            before: &old,
            after: &new,
        };
        assert!(
            nobody_is_overlooked(&[&old], &[pair], &[&new], &known),
            "{new:?}"
        );
    }
    // Another one that is still there holds the same, so only its body tells it.
    let known = Known::of(&[&old]);
    let other_body = with("new", &["x", "y"]);
    assert!(nobody_is_overlooked(&[&old], &[], &[&other_body], &known));
    assert!(!nobody_is_overlooked(&[&old], &[], &[&old], &known));
    let without = with("old", &[]);
    assert!(!nobody_is_overlooked(&[&without], &[], &[&without], &known));
    assert!(nobody_is_overlooked(
        &[&without],
        &[],
        &[&with("new", &["x"])],
        &known
    ));
    let empty = with("", &[]);
    assert!(nobody_is_overlooked(&[&empty], &[], &[&empty], &known));
}
