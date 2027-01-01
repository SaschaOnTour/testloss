//! The answers about conditions of a build, held against every build there could be (INV-13).

use crate::domain::condition::{Condition, TEST};
use crate::domain::function::{Ignored, Often};

const NAMES: [&str; 3] = [TEST, "debug_assertions", "x"];

/// The conditions that two steps make of the names.
pub(super) fn conditions() -> Vec<Condition> {
    let names = NAMES.map(Condition::named).into_iter();
    let simple: Vec<_> = names.chain([true, false].map(Condition::Is)).collect();
    let once = combined(&simple);
    let small: Vec<_> = simple.iter().chain(&once).step_by(3).cloned().collect();
    [simple, once, combined(&small)].concat()
}

fn combined(parts: &[Condition]) -> Vec<Condition> {
    let pairs = parts
        .iter()
        .flat_map(|one| parts.iter().map(move |other| (one.clone(), other.clone())));
    let joined = pairs.flat_map(|(one, other)| [one.clone().and(other.clone()), one.or(other)]);
    let not = parts.iter().cloned().map(Condition::opposite);
    not.chain(joined).collect()
}

/// Which names are set in each build.
fn builds() -> impl Iterator<Item = [bool; 3]> {
    (0..8).map(|build| [0, 1, 2].map(|name| build >> name & 1 == 1))
}

fn holds(condition: &Condition, build: [bool; 3]) -> bool {
    condition.holds_if(&|name| {
        let mut names = NAMES.iter().zip(build);
        names.any(|(known, is_set)| *known == name && is_set)
    })
}

/// The one answer, if all are the same.
fn common(mut answers: impl Iterator<Item = bool>) -> Option<bool> {
    let first = answers.next()?;
    answers.all(|answer| answer == first).then_some(first)
}

#[test]
fn a_condition_is_true_or_false_if_it_is_so_in_every_build() {
    for one in conditions() {
        let in_all = builds().map(|build| holds(&one, build));
        assert_eq!(one.truth(), common(in_all), "{one:?}");
        let in_tests = builds().filter(|build| build[0]);
        let truth = common(in_tests.map(|build| holds(&one, build)));
        assert_eq!(one.truth_in_tests(), truth, "{one:?}");
        let left_out = match truth {
            Some(true) => Ignored::Never,
            Some(false) => Ignored::Always,
            None => Ignored::Sometimes,
        };
        assert_eq!(one.leaves_out(), left_out, "{one:?}");
    }
}

#[test]
fn what_two_conditions_have_to_do_with_each_other_is_so_in_every_build() {
    let conditions = conditions();
    for (one, other) in conditions.iter().step_by(13).flat_map(|one| {
        let others = conditions.iter().step_by(17);
        others.map(move |other| (one, other))
    }) {
        // Tests are built with debug assertions.
        let mut usual = builds().filter(|[test, debug, _]| !test || *debug);
        let implies = usual.all(|build| !holds(one, build) || holds(other, build));
        assert_eq!(one.implies(other), implies, "{one:?} {other:?}");
        let runs = builds().filter(|build| build[0] && holds(other, *build));
        let Some(in_runs) = runs.map(|build| holds(one, build)).max() else {
            continue;
        };
        let runs = builds().filter(|build| build[0] && holds(other, *build));
        let often = match (in_runs, common(runs.map(|build| holds(one, build)))) {
            (_, None) => Often::Sometimes,
            (true, _) => Often::Always,
            (false, _) => Often::Never,
        };
        assert_eq!(one.how_often_in(other), often, "{one:?} {other:?}");
    }
}

#[test]
fn what_a_test_without_runs_is_held_to_is_what_it_would_be_if_it_ran() {
    let never = Condition::Is(false);
    for (one, often) in [
        (Condition::ALWAYS, Often::Always),
        (Condition::named("x"), Often::Sometimes),
        (never.clone(), Often::Never),
    ] {
        assert_eq!(one.how_often_in(&never), often);
    }
}

/// With too many names nothing is claimed.
#[test]
fn a_condition_of_very_many_names_is_open() {
    let of = |count: usize| {
        let names = (0..count).map(|one| Condition::named(&format!("{one:02}")));
        let all: Vec<_> = names.collect();
        Condition::All(all.clone())
            .opposite()
            .or(Condition::All(all))
    };
    assert_eq!(of(12).truth(), Some(true));
    assert_eq!(of(13).truth(), None);
}

/// Brackets can stand very deep in each other, and each level asks what holds there.
#[test]
fn a_condition_does_not_grow_where_nothing_is_added() {
    let [a, b] = ["a", "b"].map(Condition::named);
    let deep = (0..9).fold(a.clone(), |one, _| one.and_all([]));
    assert_eq!(deep, Condition::All(vec![a.clone()]));
    assert_eq!(
        deep.and(b.clone()),
        Condition::All(vec![a.clone(), b.clone()])
    );
    assert_eq!(a.clone().or(b.clone()), Condition::Any(vec![a, b]));
}
