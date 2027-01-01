//! Marks under conditions made at random, held against every build and every run there could be (INV-13).

use proptest::prelude::*;

use super::super::support::Repo;
use super::condition::{Condition, OPEN, condition};
use super::config;

/// What a condition says at a Rust test, its module, or its assertion.
#[derive(Clone, Copy, Debug)]
enum Attribute {
    Cfg,
    /// `cfg_attr(…, cfg(any()))`
    NotBuilt,
    /// `cfg_attr(…, ignore)`
    Ignore,
}

type Marks = Vec<(Attribute, Condition)>;

fn marks() -> impl Strategy<Value = Marks> {
    let attribute = prop_oneof![
        3 => Just(Attribute::Cfg),
        1 => Just(Attribute::NotBuilt),
        1 => Just(Attribute::Ignore),
    ];
    prop::collection::vec((attribute, condition()), 0..3)
}

fn attributes(marks: &Marks) -> String {
    let marks = marks.iter().map(|(attribute, condition)| {
        let condition = condition.of_a_build();
        match attribute {
            Attribute::Cfg => format!("#[cfg({condition})]\n"),
            Attribute::NotBuilt => format!("#[cfg_attr({condition}, cfg(any()))]\n"),
            Attribute::Ignore => format!("#[cfg_attr({condition}, ignore)]\n"),
        }
    });
    marks.collect()
}

/// Whether what has the marks runs in the build whose features are the bits of `build`.
fn runs(marks: &Marks, build: usize) -> bool {
    marks.iter().all(|(attribute, condition)| {
        let holds = condition.holds(&mut |one| build & (1 << one) != 0);
        holds == matches!(attribute, Attribute::Cfg)
    })
}

/// Whether it is so in all of the cases, in some, or in none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Often {
    Always,
    Sometimes,
    Never,
}

fn often(cases: impl Iterator<Item = bool>) -> Often {
    let cases: Vec<_> = cases.collect();
    match (cases.contains(&true), cases.contains(&false)) {
        (true, false) => Often::Always,
        (true, true) => Often::Sometimes,
        (false, _) => Often::Never,
    }
}

fn is_lost(file: &str, old: &str, new: &str) -> bool {
    !Repo::changed(&[(file, old)], &[(file, new)])
        .findings()
        .is_empty()
}

/// The test runs less often now if and only if it is reported, be it from one that runs always or one
/// that runs sometimes.
fn is_judged_right(
    file: &str,
    [always, sometimes]: [&str; 2],
    new: &str,
    runs: Often,
) -> Result<(), TestCaseError> {
    prop_assert_eq!(is_lost(file, always, new), runs > Often::Always, "{}", new);
    prop_assert_eq!(
        is_lost(file, sometimes, new),
        runs > Often::Sometimes,
        "{}",
        new
    );
    Ok(())
}

fn rust(of_module: &Marks, of_test: &Marks, of_assertion: &Marks) -> String {
    format!(
        "{}mod m {{\n{}#[test]\nfn a() {{\n{}assert!(y);\n}}\n}}\n",
        attributes(of_module),
        attributes(of_test),
        attributes(of_assertion)
    )
}

fn without_ignore(marks: Marks) -> Marks {
    let marks = marks.into_iter();
    marks
        .filter(|(attribute, _)| !matches!(attribute, Attribute::Ignore))
        .collect()
}

/// A decorator with its conditions, or the same in `pytestmark`.
fn python(above: &[Vec<Condition>], of_all: &[Vec<Condition>]) -> String {
    let written = |conditions: &Vec<Condition>| {
        let words = ["True", "False", "not ", " and ", " or "];
        let conditions = conditions.iter().map(|one| one.written(words, ["(", ")"]));
        let conditions: Vec<_> = conditions.collect();
        format!("pytest.mark.skipif({}, reason='y')", conditions.join(", "))
    };
    let above = above.iter().map(|one| format!("@{}\n", written(one)));
    let of_all: Vec<_> = of_all.iter().map(written).collect();
    format!(
        "import pytest\npytestmark = [{}]\n{}def test_a():\n    assert y\n",
        of_all.join(", "),
        above.collect::<String>()
    )
}

/// Whether the test is skipped, if what is open is decided by the bits of `run`, and each time anew.
fn is_skipped(marks: &[Vec<Condition>], run: usize) -> bool {
    let mut asked = 0;
    let mut decide = |_| {
        asked += 1;
        run & (1 << (asked - 1)) != 0
    };
    // None of them is left out, so that each has the same bits in every run.
    let holds: Vec<_> = marks
        .iter()
        .flatten()
        .map(|one| one.holds(&mut decide))
        .collect();
    holds.contains(&true)
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_rust_test_is_ignored_as_often_as_no_build_runs_it(of_module in marks(), of_test in marks()) {
        let of_module = without_ignore(of_module);
        let plain = vec![];
        let often = often((0..1 << OPEN).map(|build| runs(&of_module, build) && runs(&of_test, build)));
        let some = vec![(Attribute::Cfg, Condition::Open(0))];
        let old = [rust(&plain, &plain, &plain), rust(&plain, &some, &plain)];
        is_judged_right("a.rs", old.each_ref().map(String::as_str), &rust(&of_module, &of_test, &plain), often)?;
    }

    /// The test itself is there in some build, or its assertion would be no loss of its own.
    #[test]
    fn an_assertion_is_lost_if_no_build_has_it(of_test in condition(), of_assertion in marks()) {
        let in_some = Condition::Or(Box::new(of_test), Box::new(Condition::Open(0)));
        let of_test = vec![(Attribute::Cfg, in_some)];
        let of_assertion = without_ignore(of_assertion);
        let plain = vec![];
        let both = often((0..1 << OPEN).map(|build| runs(&of_test, build) && runs(&of_assertion, build)));
        let old = rust(&plain, &of_test, &plain);
        let new = rust(&plain, &of_test, &of_assertion);
        prop_assert_eq!(is_lost("a.rs", &old, &new), both == Often::Never, "{}", new);
    }

    #[test]
    fn a_python_test_is_ignored_as_often_as_a_mark_skips_it(
        above in prop::collection::vec(prop::collection::vec(condition(), 1..3), 0..3),
        of_all in prop::collection::vec(prop::collection::vec(condition(), 1..3), 0..2),
    ) {
        const DECISIONS: usize = 14;
        let marks = [&above[..], &of_all[..]].concat();
        let often = often((0..1 << DECISIONS).map(|run| !is_skipped(&marks, run)));
        let plain = python(&[], &[]);
        let some = python(&[vec![Condition::Open(0)]], &[]);
        is_judged_right("test_a.py", [&plain, &some], &python(&above, &of_all), often)?;
    }
}
