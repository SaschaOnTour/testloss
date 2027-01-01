//! What a function lost between the two trees.

use std::collections::BTreeMap;

use contracts::{ensures, requires};

use super::finding::{Count, Finding, Kind, NewHelper, Revision, Role, Unit, all_fell};
use super::function::{Called, Function, Ignored, Says};
use super::pairing::{Pair, said};
use super::{contract, tables};

/// The asserting functions of the working tree by name.
pub(crate) type Helpers<'a> = BTreeMap<&'a str, Vec<&'a Function>>;

/// Whether each way in which the function became weaker is among the losses. It asks for less than
/// is reported, but for nothing that depends on how the losses are found.
pub(super) fn names_what_became_weaker(pair: Pair, losses: &[Finding]) -> bool {
    let is_named = |kind| losses.iter().any(|loss| loss.kind == kind);
    names_what_it_is_no_more(pair, is_named)
        && names_what_it_asserts_no_more(pair, is_named)
        && (!contract::asks_for_less(pair) || is_named(Kind::WeakerContract))
}

fn names_what_it_is_no_more(Pair { before, after }: Pair, is_named: impl Fn(Kind) -> bool) -> bool {
    let is_no_test = before.is_test && !after.is_test;
    let is_left_out = left_out(after) > left_out(before) || lost_its_call(before, after);
    let is_left_out = before.is_test && is_left_out;
    let may_return = before.should_panic && !after.should_panic;
    (!is_no_test || is_named(Kind::TestAttributeLost))
        && (!is_left_out || is_named(Kind::TestIgnored))
        && (!may_return || is_named(Kind::ShouldPanicLost))
}

/// How far the function is left out of a run, be it by a mark or not.
fn left_out(function: &Function) -> Ignored {
    function.ignored.max(function.left_out.ignored)
}

fn lost_its_call(before: &Function, after: &Function) -> bool {
    before.called == Called::Yes && matches!(after.called, Called::No(_))
}

fn names_what_it_asserts_no_more(
    Pair { before, after }: Pair,
    is_named: impl Fn(Kind) -> bool,
) -> bool {
    let change = |what| after.saying(what).cmp(&before.saying(what));
    if after.assertions.len() < before.assertions.len() {
        return is_named(Kind::FewerAssertions);
    }
    let compares_less = change(Says::WhatAValueIs).is_lt();
    let helpers_check_more = change(Says::WhatAHelperChecks).is_gt();
    !compares_less || helpers_check_more || is_named(Kind::WeakerAssertions)
}

/// The losses of a function that is still there (INV-5, INV-12).
#[ensures(pair.before != pair.after || ret.is_empty())]
#[ensures(all_fell(&ret))]
#[ensures(names_what_became_weaker(pair, &ret))]
pub(crate) fn of_pair(pair: Pair, helpers: &Helpers) -> Vec<Finding> {
    [
        attribute_lost(pair),
        ignored(pair),
        should_panic_lost(pair),
        assertions(pair, helpers),
        weaker_contract(pair),
        cases(pair),
    ]
    .into_iter()
    .flatten()
    .map(|loss| Finding {
        // A test that lost its attribute was one.
        role: Some(Role::of(pair.before)),
        ..loss
    })
    .collect()
}

/// A finding on a function in the working tree.
fn on(function: &Function, kind: Kind) -> Finding {
    Finding {
        file: function.place.file.clone(),
        line: Some(function.place.line),
        kind,
        revision: Revision::New,
        language: None,
        role: Some(Role::of(function)),
        name: Some(function.name.clone()),
        count: None,
        new_helpers: Vec::new(),
        perhaps_now: None,
        contract: None,
        because: None,
    }
}

fn attribute_lost(Pair { before, after }: Pair) -> Option<Finding> {
    let lost = (before.has_test_attribute && !after.has_test_attribute)
        || (before.is_test && !after.is_test);
    lost.then(|| on(after, Kind::TestAttributeLost))
}

/// A test that runs less often than before. Where a condition stands does not matter. But a file may
/// only seem to be left out, so a mark in one that seemed so before counts as well.
fn ignored(Pair { before, after }: Pair) -> Option<Finding> {
    let is_marked = after.ignored > before.ignored;
    let was_let_in = after.left_out.ignored < before.left_out.ignored;
    let runs_less = left_out(after) > left_out(before) || is_marked && !was_let_in;
    let because = match &after.called {
        _ if is_marked => None,
        Called::No(because) if !runs_less => Some(because.clone()),
        _ => Some(after.left_out.because.clone()),
    };
    let is_lost = runs_less || lost_its_call(before, after);
    (before.is_test && is_lost).then(|| Finding {
        because,
        ..on(after, Kind::TestIgnored)
    })
}

fn should_panic_lost(Pair { before, after }: Pair) -> Option<Finding> {
    let lost = before.should_panic && !after.should_panic;
    lost.then(|| on(after, Kind::ShouldPanicLost))
}

/// Fewer assertions, or else fewer that compare a value.
fn assertions(pair: Pair, helpers: &Helpers) -> Option<Finding> {
    let (kind, count) = fewer(pair).or_else(|| weaker(pair))?;
    Some(Finding {
        count: Some(count),
        new_helpers: new_helpers(pair, helpers),
        because: more_idle(pair),
        ..on(pair.after, kind)
    })
}

/// Says that assertions are still there which no longer count.
fn more_idle(Pair { before, after }: Pair) -> Option<String> {
    let more = after.idle.saturating_sub(before.idle);
    let because = "assertions that are never reached or compare constants are not counted, here";
    (more > 0).then(|| format!("{because} {more}"))
}

fn weaker_contract(pair: Pair) -> Option<Finding> {
    let weakened = contract::weakened(pair)?;
    Some(Finding {
        contract: Some(weakened),
        ..on(pair.after, Kind::WeakerContract)
    })
}

fn cases(pair: Pair) -> Option<Finding> {
    let count = tables::fewer(pair)?;
    Some(Finding {
        count: Some(count),
        ..on(pair.after, Kind::FewerCases)
    })
}

fn fewer(Pair { before, after }: Pair) -> Option<(Kind, Count)> {
    let count = Count {
        unit: Unit::Assertions,
        before: before.assertions.len(),
        after: after.assertions.len(),
    };
    count.fell().then_some((Kind::FewerAssertions, count))
}

/// A comparison that became the call of an asserting helper is none that was lost: the helper is
/// compared by itself.
fn weaker(Pair { before, after }: Pair) -> Option<(Kind, Count)> {
    let calls = |function: &Function| function.saying(Says::WhatAHelperChecks);
    let new_calls = calls(after).saturating_sub(calls(before));
    let count = Count {
        unit: Unit::Comparisons,
        before: before.saying(Says::WhatAValueIs),
        after: after.saying(Says::WhatAValueIs),
    };
    (count.after + new_calls < count.before).then_some((Kind::WeakerAssertions, count))
}

/// The asserting functions a test calls now and did not call before.
fn new_helpers(Pair { before, after }: Pair, helpers: &Helpers) -> Vec<NewHelper> {
    let new_calls = after.calls.difference(&before.calls);
    let called = new_calls.filter_map(|name| helpers.get(name.as_str()));
    let called = called
        .flatten()
        .filter(|helper| helper.place != after.place);
    called
        .map(|helper| NewHelper {
            name: helper.name.clone(),
            file: helper.place.file.clone(),
            line: helper.place.line,
            assertions: helper.assertions.len(),
        })
        .collect()
}

/// A test that is gone, with how many of its name there were and are (INV-12).
#[requires(after < before)]
pub(crate) fn vanished_test(test: &Function, before: usize, after: usize) -> Finding {
    Finding {
        revision: Revision::Old,
        count: Some(Count {
            unit: Unit::Tests,
            before,
            after,
        }),
        ..on(test, Kind::TestVanished)
    }
}

/// A helper that is gone, and its assertions with it, those of its contract among them.
pub(crate) fn vanished_helper(helper: &Function) -> Finding {
    Finding {
        revision: Revision::Old,
        count: Some(Count {
            unit: Unit::Assertions,
            before: said(helper).count(),
            after: 0,
        }),
        ..on(helper, Kind::HelperVanished)
    }
}
