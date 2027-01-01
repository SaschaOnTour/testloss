//! When a contract asks for less, held against right and wrong answers (INV-14).

use super::{clause, test};
use crate::domain::condition::{Condition, DEBUG_ASSERTIONS, TEST};
use crate::domain::contract::{Clause, Duty, are_shown_in, asks_for_less, weakened};
use crate::domain::function::Function;
use crate::domain::pairing::Pair;

use Duty::{Both, Caller, Function as Own};

fn with(contract: &[Clause]) -> Function {
    Function {
        contract: contract.to_vec(),
        ..test("a", "a", 1, &[])
    }
}

/// Whether the second contract asks for less than the first.
fn is_less(before: &[Clause], after: &[Clause]) -> bool {
    let (before, after) = (with(before), with(after));
    asks_for_less(Pair {
        before: &before,
        after: &after,
    })
}

/// For each place those that check all that is checked there.
#[test]
fn a_condition_has_to_stay_wherever_it_was_checked() {
    let [debug, tests, x, y] = [DEBUG_ASSERTIONS, TEST, "x", "y"].map(Condition::named);
    let places = [Condition::ALWAYS, debug, tests, x, y];
    let enough: [&[usize]; 5] = [&[0], &[0, 1], &[0, 1, 2], &[0, 3], &[0, 4]];
    for duty in [Caller, Own, Both] {
        let checked = places.each_ref().map(|one| clause(duty, "x", one.clone()));
        for (one, enough) in checked.iter().zip(enough) {
            assert!(is_less(std::slice::from_ref(one), &[]), "{one:?}");
            for (index, other) in checked.iter().enumerate() {
                let (one, other) = (std::slice::from_ref(one), std::slice::from_ref(other));
                // What a caller has to see to may not be checked in more builds either.
                let is_same = duty != Caller || one == other;
                assert_eq!(
                    is_less(one, other),
                    !(enough.contains(&index) && is_same),
                    "{one:?} {other:?}"
                );
            }
        }
    }
}

#[test]
fn only_what_is_asked_of_the_caller_may_not_be_added() {
    let new = |duty| is_less(&[], &[clause(duty, "x", Condition::named(TEST))]);
    assert!(new(Caller));
    assert!(!new(Own));
    assert!(!new(Both));
    assert!(!is_less(&[], &[]));
}

#[test]
fn one_condition_stands_for_no_other() {
    let one = clause(Own, "x", Condition::ALWAYS);
    assert!(is_less(
        std::slice::from_ref(&one),
        &[clause(Own, "y", Condition::ALWAYS)]
    ));
    assert!(is_less(
        std::slice::from_ref(&one),
        &[clause(Both, "x", Condition::ALWAYS)]
    ));
    assert!(!is_less(
        std::slice::from_ref(&one),
        &[clause(Own, "y", Condition::ALWAYS), one.clone()]
    ));
}

#[test]
fn only_conditions_of_the_function_are_shown_as_its_own() {
    let [x, y] = ["x", "y"].map(|one| clause(Own, one, Condition::ALWAYS));
    let function = with(std::slice::from_ref(&x));
    assert!(are_shown_in(&[], &function));
    assert!(are_shown_in(std::slice::from_ref(&x.shown), &function));
    assert!(!are_shown_in(&[x.shown, y.shown], &function));
}

#[test]
fn the_report_gets_what_is_gone_and_what_is_new() {
    let [x, y, z] = ["x", "y", "z"].map(|one| clause(Own, one, Condition::ALWAYS));
    let (before, after) = (with(&[x.clone(), y.clone()]), with(&[y, z.clone()]));
    let pair = Pair {
        before: &before,
        after: &after,
    };
    let change = weakened(pair).unwrap();
    assert_eq!((change.gone, change.new), (vec![x.shown], vec![z.shown]));
}
