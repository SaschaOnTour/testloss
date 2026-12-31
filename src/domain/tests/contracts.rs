//! What the contracts ask, held against right and wrong results. A contract that has become too
//! weak to tell them apart fails here.

use super::test;
use crate::domain::compare::{Comparison, accounts_for_all_gone, compare};
use crate::domain::files::{File, all_bodies_stand, is_header, snapshot_body};
use crate::domain::finding::{Kind, adds_up};
use crate::domain::function::{Function, Ignored, LeftOut, Says};
use crate::domain::language::Language;
use crate::domain::losses::{Helpers, names_what_became_weaker, of_pair};
use crate::domain::multiset::Multiset;
use crate::domain::pairing::Pair;
use crate::domain::source::{ByFile, Part, Source, is_complete, taken_in};

fn left_out(ignored: Ignored) -> LeftOut {
    LeftOut {
        ignored,
        because: String::new(),
    }
}

fn source(file: &str, parts: &[(&[&str], Ignored)]) -> Source {
    let part = |(places, ignored): &(&[&str], Ignored)| Part {
        places: places.iter().map(|&place| place.to_owned()).collect(),
        left_out: left_out(*ignored),
    };
    Source {
        file: file.to_owned(),
        functions: Vec::new(),
        parts: parts.iter().map(part).collect(),
    }
}

fn by_file(files: &[(&str, Ignored)]) -> ByFile {
    let files = files.iter();
    files
        .map(|(file, ignored)| ((*file).to_owned(), left_out(*ignored)))
        .collect()
}

#[test]
fn what_a_file_takes_in_is_taken_in_as_well_as_the_file_itself() {
    use Ignored::{Always, Never, Sometimes};
    let sources = [
        source("lib", &[(&["none", "a"], Never), (&["b"], Sometimes)]),
        source("a", &[(&["b"], Never), (&["gone"], Never)]),
        source("b", &[]),
        source("alone", &[(&["b"], Always)]),
    ];
    let right = by_file(&[("lib", Never), ("a", Never), ("b", Never)]);
    assert_eq!(taken_in(&sources, &by_file(&[("lib", Never)])), right);
    assert!(is_complete(&right, &sources));
    for wrong in [
        by_file(&[("lib", Never)]),
        by_file(&[("lib", Never), ("a", Never)]),
        by_file(&[("lib", Never), ("a", Never), ("b", Sometimes)]),
        by_file(&[("lib", Never), ("a", Sometimes), ("b", Never)]),
    ] {
        assert!(!is_complete(&wrong, &sources), "{wrong:?}");
    }
    // Neither a condition of the file nor one of the part is a fault of the result.
    let conditional = by_file(&[("lib", Sometimes), ("a", Sometimes), ("b", Sometimes)]);
    assert!(is_complete(&conditional, &sources));
    assert!(is_complete(
        &by_file(&[("alone", Never), ("b", Always)]),
        &sources
    ));
}

#[test]
fn only_a_whole_header_is_cut_off_a_snapshot() {
    let whole = b"---\nsource: a.rs\n---\nbody";
    assert_eq!(snapshot_body(whole), b"body");
    assert!(is_header(b""));
    assert!(is_header(b"---\nsource: a.rs\n---\n"));
    for wrong in [&b"---\nsource: a.rs\n---"[..], b"a\n---\n", b"---\na", b"a"] {
        assert!(!is_header(wrong), "{}", String::from_utf8_lossy(wrong));
    }
}

#[test]
fn a_multiset_holds_what_is_there_and_not_yet_taken_out() {
    let mut set: Multiset = ["a"].into_iter().collect();
    assert!(set.holds("a"));
    assert!(!set.holds("b"));
    set.remove("a");
    assert!(!set.holds("a"));
}

/// One way in which a function can become weaker, and what the loss is called.
type Weakening = (Kind, fn(&mut Function));

const WEAKENINGS: [Weakening; 6] = [
    (Kind::TestAttributeLost, |f| f.is_test = false),
    (Kind::TestIgnored, |f| f.ignored = Ignored::Sometimes),
    (Kind::TestIgnored, |f| {
        f.left_out = left_out(Ignored::Always);
    }),
    (Kind::ShouldPanicLost, |f| f.should_panic = false),
    (Kind::FewerAssertions, |f| f.assertions.truncate(1)),
    (Kind::WeakerAssertions, |f| {
        f.assertions[0].says = Says::ThatAConditionHolds;
    }),
];

#[test]
fn whatever_became_weaker_is_named_or_the_result_is_wrong() {
    let before = Function {
        should_panic: true,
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
fn the_counts_of_a_language_are_those_of_its_findings_alone() {
    let mut findings = compare(&[test("a", "a", 1, &[])], &[]).findings;
    findings[0].language = Some(Language::Rust);
    let counts = |of_kind| [(Kind::TestVanished, of_kind), (Kind::DataDeleted, 0)].into();
    assert!(adds_up(&counts(1), Language::Rust, &findings));
    assert!(!adds_up(&counts(0), Language::Rust, &findings));
    assert!(!adds_up(&counts(1), Language::Shell, &findings));
    assert!(adds_up(&counts(0), Language::Shell, &findings));
}
