//! What became of each function of the older tree: by its name first, and then by what stands in it.

use std::collections::{BTreeMap, BTreeSet};
use std::ptr;

use contracts::ensures;

use super::function::Function;
use super::pairing::{Pair, pair, related, state};
use super::renames::{self, Known};

/// The functions of one name in both trees.
#[derive(Default)]
pub(super) struct Namesakes<'a> {
    pub(super) before: Vec<&'a Function>,
    pub(super) after: Vec<&'a Function>,
}

/// What became of functions, by name and then by content.
#[derive(Default)]
pub(super) struct Fates<'a> {
    pub(super) same_name: Vec<Pair<'a>>,
    pub(super) renamed: Vec<Pair<'a>>,
    pub(super) gone: Vec<&'a Function>,
    /// Those that no function of the same name and kind stands for.
    pub(super) new: Vec<&'a Function>,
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

/// What those checks of the older tree asserted that are not gone.
fn known<'a>(
    names: &BTreeMap<&str, Namesakes<'a>>,
    tests: &Fates<'a>,
    others: &Fates<'a>,
) -> Known<'a> {
    let renamed = tests.renamed.iter().chain(&others.renamed);
    let gone = tests.gone.iter().chain(&others.gone).copied();
    let gone = gone.chain(renamed.map(|pair| pair.before));
    let gone: BTreeSet<_> = gone.map(ptr::from_ref).collect();
    let before = names.values().flat_map(|namesakes| &namesakes.before);
    let mut kept = checks(before.copied());
    kept.retain(|function| !gone.contains(&ptr::from_ref(*function)));
    Known::of(&kept)
}

/// Both trees sorted by what the functions are, so the order in which they were read or stand in their
/// file decides nothing (INV-3).
pub(super) fn by_name<'a>(
    before: &'a [Function],
    after: &'a [Function],
) -> BTreeMap<&'a str, Namesakes<'a>> {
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
#[ensures([&ret.0, &ret.1].iter().all(|fates| renames::nobody_is_overlooked(&fates.gone, &fates.renamed, &checks(fates.new.iter().copied()), &known(names, &ret.0, &ret.1))))]
pub(super) fn fates<'a>(names: &BTreeMap<&str, Namesakes<'a>>) -> (Fates<'a>, Fates<'a>) {
    let mut tests = Fates::default();
    let mut others = Fates::default();
    for namesakes in names.values() {
        pair_namesakes(namesakes, &mut tests, &mut others);
    }
    let known = known(names, &tests, &others);
    look_for_renames(&mut tests, &known);
    look_for_renames(&mut others, &known);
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

fn look_for_renames(fates: &mut Fates, known: &Known) {
    let renames = renames::find(&fates.gone, &checks(fates.new.iter().copied()), known);
    fates.renamed = renames.pairs;
    fates.gone = renames.gone;
}

/// The new checks of one side that stand for no old one.
#[ensures(ret.len() <= side.new.len() && ret.iter().all(|function| function.is_check()))]
#[test_ensures(side.new.iter().all(|new| ret.iter().any(|one| ptr::eq(*one, *new)) == super::tests::plain::is_free(new, [tests, others])))]
pub(super) fn free<'a>(
    tests: &Fates<'a>,
    others: &Fates<'a>,
    side: &Fates<'a>,
) -> Vec<&'a Function> {
    let of_tests = tests.same_name.iter().chain(&tests.renamed);
    let of_others = others.same_name.iter().chain(&others.renamed);
    let taken = of_tests.chain(of_others);
    let taken: BTreeSet<_> = taken.map(|pair| ptr::from_ref(pair.after)).collect();
    let free = checks(side.new.iter().copied()).into_iter();
    free.filter(|function| !taken.contains(&ptr::from_ref(*function)))
        .collect()
}
