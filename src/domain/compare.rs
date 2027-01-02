//! The comparison of all functions of two trees.

use std::collections::BTreeMap;

use contracts::ensures;

use super::fates::{Fates, Namesakes, by_name, fates, free};
use super::finding::{Finding, Kind, Named, Rename, Role, Sizes};
use super::function::Function;
use super::losses;
use super::multiset::Multiset;
use super::pairing::Pair;
use super::renames;
use super::successors::successors;

/// What became of the tests and helpers of the older tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Comparison {
    /// The functions that are tests or hold assertions.
    pub(crate) functions: Sizes,
    pub(crate) tests: Sizes,
    pub(crate) findings: Vec<Finding>,
    pub(crate) renamed: Vec<Rename>,
}

/// Whether of each name as many checks have vanished, changed or are renamed, and so are reported, as there
/// are fewer functions of that name than there were checks (INV-1).
pub(super) fn accounts_for_all_gone(
    before: &[Function],
    after: &[Function],
    result: &Comparison,
) -> bool {
    let is_gone = |finding: &&Finding| {
        matches!(
            finding.kind,
            Kind::TestVanished | Kind::CaseChanged | Kind::HelperVanished
        )
    };
    let vanished = result.findings.iter().filter(is_gone);
    let vanished = vanished.filter_map(|finding| finding.name.as_deref());
    let renamed = result.renamed.iter().map(|rename| &*rename.from.name);
    let still_there = after.iter().map(|function| &*function.name);
    let accounted: Multiset<_> = vanished.chain(renamed).chain(still_there).collect();
    let checks = before.iter().filter(|function| function.is_check());
    let checks: Multiset<_> = checks.map(|function| &*function.name).collect();
    checks.shared(&accounted) == checks.len()
}

/// Compares the functions of the older tree with those of the working tree (INV-2, INV-5).
#[ensures(before != after || ret.findings.is_empty() && ret.renamed.is_empty())]
#[ensures(accounts_for_all_gone(before, after, &ret))]
#[ensures(ret.findings.iter().all(|finding| finding.kind != Kind::CaseChanged || finding.perhaps_now.is_some()))]
pub(crate) fn compare(before: &[Function], after: &[Function]) -> Comparison {
    let names = by_name(before, after);
    let (tests, others) = fates(&names);
    let sizes = |counts: fn(&Function) -> bool| Sizes {
        before: count(before, counts),
        after: count(after, counts),
    };
    let became = Became::of(&tests, &others, (before, after));
    let renamed = tests.renamed.iter().chain(&others.renamed);
    Comparison {
        functions: sizes(Function::is_check),
        tests: sizes(|f| f.is_test),
        findings: findings(&tests, &others, &names, &helpers(after), &became),
        renamed: renamed.map(rename).collect(),
    }
}

fn findings(
    tests: &Fates,
    others: &Fates,
    names: &BTreeMap<&str, Namesakes>,
    helpers: &losses::Helpers,
    became: &Became,
) -> Vec<Finding> {
    let tests_there = tests.same_name.iter().chain(&tests.renamed);
    let others_there = others.same_name.iter().chain(&others.renamed);
    let losses = tests_there.chain(others_there);
    let losses = losses.flat_map(|pair| losses::of_pair(*pair, helpers));
    let vanished_tests = tests.gone.iter().zip(&became.tests);
    let vanished_tests = vanished_tests.map(|(test, now)| Finding {
        perhaps_now: now.map(Named::from),
        ..vanished_test(test, now.is_some(), names)
    });
    let vanished_helpers = others.gone.iter().zip(&became.others);
    let vanished_helpers = vanished_helpers.map(|(helper, now)| Finding {
        perhaps_now: now.map(Named::from),
        ..losses::vanished_helper(helper)
    });
    losses
        .chain(vanished_tests)
        .chain(vanished_helpers)
        .collect()
}

/// The call of a helper has changed if it became another one.
fn vanished_test(
    test: &Function,
    became_another: bool,
    names: &BTreeMap<&str, Namesakes>,
) -> Finding {
    let namesakes = &names[test.name.as_str()];
    let count = |functions: &[&Function]| functions.iter().filter(|f| f.is_test).count();
    let vanished = losses::vanished_test(test, count(&namesakes.before), count(&namesakes.after));
    let kind = if became_another && !test.words.is_empty() {
        Kind::CaseChanged
    } else {
        vanished.kind
    };
    Finding { kind, ..vanished }
}

/// What may have become of each function that is gone, by its place among them.
struct Became<'a> {
    tests: Vec<Option<&'a Function>>,
    others: Vec<Option<&'a Function>>,
}

impl<'a> Became<'a> {
    fn of(tests: &Fates<'a>, others: &Fates<'a>, trees: (&[Function], &[Function])) -> Self {
        let perhaps =
            |fates: &Fates<'a>| renames::perhaps(&fates.gone, &free(tests, others, fates));
        let calls = successors(&tests.gone, &tests.new, trees).into_iter();
        let calls = calls.map(|place| place.map(|place| tests.new[place]));
        let of_tests = calls.zip(perhaps(tests));
        Self {
            tests: of_tests.map(|(call, other)| call.or(other)).collect(),
            others: perhaps(others),
        }
    }
}

fn helpers(functions: &[Function]) -> losses::Helpers<'_> {
    let mut helpers = losses::Helpers::new();
    for function in functions.iter().filter(|f| !f.assertions.is_empty()) {
        helpers.entry(&function.name).or_default().push(function);
    }
    helpers
}

fn count(functions: &[Function], counts: fn(&Function) -> bool) -> usize {
    functions.iter().filter(|f| counts(f)).count()
}

fn rename(pair: &Pair) -> Rename {
    Rename {
        language: None,
        role: Role::of(pair.before),
        from: pair.before.into(),
        to: pair.after.into(),
    }
}
