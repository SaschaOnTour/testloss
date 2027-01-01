//! The comparison of all functions of two trees.

use std::collections::{BTreeMap, BTreeSet};
use std::ptr;

use contracts::ensures;

use super::finding::{Finding, Kind, Rename, Role, Sizes};
use super::function::Function;
use super::losses;
use super::multiset::Multiset;
use super::pairing::{Pair, pair, related, state};
use super::renames;
use super::successors::Successors;

/// What became of the tests and helpers of the older tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Comparison {
    /// The functions that are tests or hold assertions.
    pub(crate) functions: Sizes,
    pub(crate) tests: Sizes,
    pub(crate) findings: Vec<Finding>,
    pub(crate) renamed: Vec<Rename>,
}

/// The functions of one name in both trees.
#[derive(Default)]
struct Namesakes<'a> {
    before: Vec<&'a Function>,
    after: Vec<&'a Function>,
}

/// What became of functions, by name and then by content.
#[derive(Default)]
struct Fates<'a> {
    same_name: Vec<Pair<'a>>,
    renamed: Vec<Pair<'a>>,
    gone: Vec<&'a Function>,
    /// Those that no function of the same name and kind stands for.
    new: Vec<&'a Function>,
}

impl Fates<'_> {
    /// How many checks of the older tree have a fate here.
    fn checks_before(&self) -> usize {
        let still_there = self.same_name.iter().chain(&self.renamed);
        let still_there = still_there.filter(|pair| pair.before.is_check());
        still_there.count() + self.gone.len()
    }
}

fn checks_before(names: &BTreeMap<&str, Namesakes>) -> usize {
    let before = names.values().flat_map(|namesakes| &namesakes.before);
    before.filter(|function| function.is_check()).count()
}

/// Whether of each name as many checks have vanished or are renamed, and so are reported, as there
/// are fewer functions of that name than there were checks (INV-1).
pub(super) fn accounts_for_all_gone(
    before: &[Function],
    after: &[Function],
    result: &Comparison,
) -> bool {
    let is_gone =
        |finding: &&Finding| matches!(finding.kind, Kind::TestVanished | Kind::HelperVanished);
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
pub(crate) fn compare(before: &[Function], after: &[Function]) -> Comparison {
    let names = by_name(before, after);
    let (tests, others) = fates(&names);
    let sizes = |counts: fn(&Function) -> bool| Sizes {
        before: count(before, counts),
        after: count(after, counts),
    };
    let successors = Successors::among(before, after, &tests.new);
    let renamed = tests.renamed.iter().chain(&others.renamed);
    Comparison {
        functions: sizes(Function::is_check),
        tests: sizes(|f| f.is_test),
        findings: findings(&tests, &others, &names, &helpers(after), &successors),
        renamed: renamed.map(rename).collect(),
    }
}

/// Both trees sorted by what the functions are, so the order in which they were read or stand in their
/// file decides nothing (INV-3).
fn by_name<'a>(before: &'a [Function], after: &'a [Function]) -> BTreeMap<&'a str, Namesakes<'a>> {
    let mut names: BTreeMap<&str, Namesakes> = BTreeMap::new();
    for function in in_order(before) {
        names
            .entry(&function.name)
            .or_default()
            .before
            .push(function);
    }
    for function in in_order(after) {
        names
            .entry(&function.name)
            .or_default()
            .after
            .push(function);
    }
    names
}

#[ensures(ret.len() == functions.len() && ret.is_sorted_by_key(|function| content(function)))]
fn in_order(functions: &[Function]) -> Vec<&Function> {
    let mut sorted: Vec<_> = functions.iter().collect();
    sorted.sort_by(|one, other| content(one).cmp(&content(other)));
    sorted
}

/// All that the pairing goes by, and the line only where that is the same.
fn content(function: &Function) -> impl Ord {
    (
        (&function.place.file, &function.modules, &function.body),
        (
            state(function),
            &function.assertions,
            &function.contract,
            &function.calls,
        ),
        function.place.line,
    )
}

/// The fates of the tests and of all other functions. No check of the older tree is dropped on the
/// way (INV-1).
///
/// A function can change sides: a test may have lost its attribute, and a helper gained one. Where the
/// two are related that is certain. Where they only have the name in common, a rename goes before.
#[ensures(ret.0.checks_before() + ret.1.checks_before() == checks_before(names))]
#[ensures([&ret.0, &ret.1].iter().all(|fates| renames::nobody_is_overlooked(&fates.gone, &fates.renamed, &checks(fates.new.iter().copied()))))]
fn fates<'a>(names: &BTreeMap<&str, Namesakes<'a>>) -> (Fates<'a>, Fates<'a>) {
    let mut tests = Fates::default();
    let mut others = Fates::default();
    for namesakes in names.values() {
        pair_namesakes(namesakes, &mut tests, &mut others);
    }
    look_for_renames(&mut tests);
    look_for_renames(&mut others);
    pair_by_name_alone(&mut tests, &others);
    pair_by_name_alone(&mut others, &tests);
    (tests, others)
}

fn pair_namesakes<'a>(names: &Namesakes<'a>, tests: &mut Fates<'a>, others: &mut Fates<'a>) {
    let (tests_before, others_before) = split(&names.before);
    let (tests_after, others_after) = split(&names.after);
    let kept = pair(&tests_before, &tests_after);
    let kept_others = pair(&others_before, &others_after);
    // A function that checked nothing has nothing to lose, so it takes no new test for itself.
    let helpers = checks(kept_others.only_before);
    let lost_attribute = related(&kept.only_before, &kept_others.only_after);
    let gained_attribute = related(&helpers, &kept.only_after);
    // What such a function checks by now is new, though its name is not.
    let began_to_check = kept_others.pairs.iter();
    let began_to_check = began_to_check.filter(|pair| !pair.before.is_check());
    others.new.extend(began_to_check.map(|pair| pair.after));
    others.new.extend(lost_attribute.only_after);
    tests.same_name.extend(kept.pairs);
    tests.same_name.extend(lost_attribute.pairs);
    tests.gone.extend(lost_attribute.only_before);
    tests.new.extend(gained_attribute.only_after);
    others.same_name.extend(kept_others.pairs);
    others.same_name.extend(gained_attribute.pairs);
    others.gone.extend(gained_attribute.only_before);
}

/// Pairs what is still gone with the new ones on the other side that have its name and are no rename.
fn pair_by_name_alone<'a>(fates: &mut Fates<'a>, others: &Fates<'a>) {
    let taken = others.same_name.iter().chain(&others.renamed);
    let taken: BTreeSet<_> = taken.map(|pair| ptr::from_ref(pair.after)).collect();
    let new = others.new.iter().copied();
    let free = new.filter(|function| !taken.contains(&ptr::from_ref(*function)));
    let mut names: BTreeMap<&str, Namesakes> = BTreeMap::new();
    for function in std::mem::take(&mut fates.gone) {
        names
            .entry(&function.name)
            .or_default()
            .before
            .push(function);
    }
    for function in free {
        names
            .entry(&function.name)
            .or_default()
            .after
            .push(function);
    }
    for Namesakes { before, after } in names.into_values() {
        let pairing = pair(&before, &after);
        fates.same_name.extend(pairing.pairs);
        fates.gone.extend(pairing.only_before);
    }
}

/// The tests and the other functions.
fn split<'a>(functions: &[&'a Function]) -> (Vec<&'a Function>, Vec<&'a Function>) {
    functions.iter().partition(|function| function.is_test)
}

fn checks<'a>(functions: impl IntoIterator<Item = &'a Function>) -> Vec<&'a Function> {
    let functions = functions.into_iter();
    functions.filter(|function| function.is_check()).collect()
}

fn look_for_renames(fates: &mut Fates) {
    let renames = renames::find(&fates.gone, &checks(fates.new.iter().copied()));
    fates.renamed = renames.pairs;
    fates.gone = renames.gone;
}

fn findings(
    tests: &Fates,
    others: &Fates,
    names: &BTreeMap<&str, Namesakes>,
    helpers: &losses::Helpers,
    successors: &Successors,
) -> Vec<Finding> {
    let tests_there = tests.same_name.iter().chain(&tests.renamed);
    let others_there = others.same_name.iter().chain(&others.renamed);
    let losses = tests_there.chain(others_there);
    let losses = losses.flat_map(|pair| losses::of_pair(*pair, helpers));
    let vanished_tests = tests.gone.iter().map(|test| Finding {
        perhaps_now: successors.of(test),
        ..vanished_test(test, names)
    });
    let vanished_helpers = others.gone.iter().map(|h| losses::vanished_helper(h));
    losses
        .chain(vanished_tests)
        .chain(vanished_helpers)
        .collect()
}

fn vanished_test(test: &Function, names: &BTreeMap<&str, Namesakes>) -> Finding {
    let namesakes = &names[test.name.as_str()];
    let count = |functions: &[&Function]| functions.iter().filter(|f| f.is_test).count();
    losses::vanished_test(test, count(&namesakes.before), count(&namesakes.after))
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
