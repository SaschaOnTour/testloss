//! Tests that share their few assertions, joined and split up at random (INV-3, INV-11).

use proptest::prelude::*;

use super::super::support::Repo;
use super::config;

/// A test with these assertions, and a body of its own.
fn test(name: &str, number: usize, checks: &[usize]) -> String {
    let asserted = checks.iter().map(|check| format!("assert!(x{check});"));
    let asserted: String = asserted.collect();
    format!("mod m{number} {{ #[test] fn {name}{number}() {{ {name}{number}x(); {asserted} }} }}\n")
}

fn all(name: &str, tests: &[Vec<usize>]) -> String {
    let tests = tests.iter().enumerate();
    tests
        .map(|(number, checks)| test(name, number, checks))
        .collect()
}

/// The assertions of one test.
fn checks() -> impl Strategy<Value = Vec<usize>> {
    prop::collection::vec(0..4usize, 1..4)
}

/// One of several tests of one name, each in a module of its own.
#[derive(Clone, Debug)]
struct Namesake {
    checks: Vec<usize>,
    /// Which of a few names it has, before and after.
    names: [usize; 2],
    is_ignored: bool,
    /// What it asserts more in the end.
    more: Vec<usize>,
}

fn namesakes() -> impl Strategy<Value = Vec<Namesake>> {
    let names = [0..3usize, 0..3usize];
    let more = prop::collection::vec(0..4usize, 0..2);
    let one = (checks(), names, any::<bool>(), more);
    let one = one.prop_map(|(checks, names, is_ignored, more)| Namesake {
        checks,
        names,
        is_ignored,
        more,
    });
    prop::collection::vec(one, 2..6)
}

/// The tests as they are before or after, each in its module, in this order.
fn in_order(tests: &[Namesake], order: &[usize], is_after: bool) -> String {
    let written = order
        .iter()
        .filter_map(|number| Some((number, tests.get(*number)?)));
    let written = written.map(|(number, test)| {
        let more = if is_after { &test.more[..] } else { &[] };
        let checks = test.checks.iter().chain(more);
        let checks: Vec<_> = checks.map(|check| format!("assert!(x{check});")).collect();
        let checks = checks.concat();
        let mark = if test.is_ignored { "#[ignore]" } else { "" };
        let (name, after) = (test.names[usize::from(is_after)], usize::from(is_after));
        format!("mod m{number} {{ #[test] {mark} fn n{name}() {{ let y = {after}; {checks} }} }}\n")
    });
    written.collect()
}

/// The findings without their lines.
fn findings(old: &str, new: &str) -> Vec<String> {
    let found = Repo::changed(&[("a.rs", old)], &[("a.rs", new)]).findings();
    let found = found.iter().map(|one| {
        let words = one.split(' ').filter(|word| !word.starts_with("a.rs"));
        words.collect::<Vec<_>>().join(" ")
    });
    let mut found: Vec<_> = found.collect();
    found.sort();
    found
}

proptest! {
    #![proptest_config(config())]

    /// INV-3
    #[test]
    fn the_order_of_tests_of_one_name_decides_nothing(
        tests in namesakes(),
        before in Just((0..6usize).collect::<Vec<_>>()).prop_shuffle(),
        after in Just((0..6usize).collect::<Vec<_>>()).prop_shuffle(),
    ) {
        let as_written: Vec<_> = (0..6).collect();
        let expected = findings(&in_order(&tests, &as_written, false), &in_order(&tests, &as_written, true));
        let (old, new) = (in_order(&tests, &before, false), in_order(&tests, &after, true));
        prop_assert_eq!(findings(&old, &new), expected, "{}{}", old, new);
    }

    /// Whatever else is new beside them, and however they stand.
    #[test]
    fn tests_that_were_joined_in_any_way_are_all_found(
        // Each old test, and to which new one it goes.
        old in prop::collection::vec((checks(), 0..4usize), 1..7),
        others in prop::collection::vec(checks(), 0..3),
        order in Just((0..7usize).collect::<Vec<_>>()).prop_shuffle(),
    ) {
        let mut new: Vec<Vec<usize>> = vec![Vec::new(); 4];
        for (checks, to) in &old {
            new[*to].extend(checks);
        }
        new.extend(others);
        let order = order.into_iter().filter(|index| *index < new.len());
        let new: Vec<_> = order.map(|index| new[index].clone()).collect();
        let old: Vec<_> = old.into_iter().map(|(checks, _)| checks).collect();
        let (old, new) = (all("old", &old), all("new", &new));
        let found = Repo::changed(&[("a.rs", &old)], &[("a.rs", &new)]).findings();
        prop_assert!(found.is_empty(), "{:?}\n{}{}", found, old, new);
    }

    /// Each row stands in several tables, and the tables change places.
    #[test]
    fn the_one_table_that_lost_a_row_is_the_one_reported(
        tables in prop::collection::vec(prop::collection::btree_set(0..5usize, 2..5), 1..5),
        shorter in any::<prop::sample::Index>(),
        turn in any::<bool>(),
    ) {
        let written = |tables: &[Vec<usize>]| {
            let tables = tables.iter().map(|rows| format!("f({rows:?});"));
            format!("#[test]\nfn a() {{ {} }}\n", tables.collect::<String>())
        };
        let old: Vec<Vec<_>> = tables.into_iter().map(Vec::from_iter).collect();
        let mut new = old.clone();
        let index = shorter.index(old.len());
        new[index].pop();
        let count = old[index].len();
        if turn {
            new.reverse();
        }
        let found = Repo::changed(&[("a.rs", &written(&old))], &[("a.rs", &written(&new))]).findings();
        prop_assert_eq!(found, [format!("fewer_cases a a.rs:2 new {count}->{} cases", count - 1)]);
    }
}
