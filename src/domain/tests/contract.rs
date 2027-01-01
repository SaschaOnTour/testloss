//! When a contract asks for less, held against right and wrong answers (INV-14).

use super::{clause, test};
use crate::domain::contract::{Checked, Clause, Duty, are_shown_in, asks_for_less, weakened};
use crate::domain::function::Function;
use crate::domain::pairing::Pair;

use Checked::{Everywhere, InSomeBuilds, OnlyInTests};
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

#[test]
fn a_condition_has_to_stay_wherever_it_was_checked() {
    for duty in [Caller, Own, Both] {
        let checked = [Everywhere, InSomeBuilds, OnlyInTests].map(|one| clause(duty, "x", one));
        for (index, one) in checked.iter().enumerate() {
            assert!(is_less(std::slice::from_ref(one), &[]), "{one:?}");
            for (other_index, other) in checked.iter().enumerate() {
                let (one, other) = (std::slice::from_ref(one), std::slice::from_ref(other));
                assert_eq!(
                    is_less(one, other),
                    other_index > index,
                    "{one:?} {other:?}"
                );
            }
        }
    }
}

#[test]
fn only_what_is_asked_of_the_caller_may_not_be_added() {
    let new = |duty| is_less(&[], &[clause(duty, "x", OnlyInTests)]);
    assert!(new(Caller));
    assert!(!new(Own));
    assert!(!new(Both));
    assert!(!is_less(&[], &[]));
}

#[test]
fn one_condition_stands_for_no_other() {
    let one = clause(Own, "x", Everywhere);
    assert!(is_less(
        std::slice::from_ref(&one),
        &[clause(Own, "y", Everywhere)]
    ));
    assert!(is_less(
        std::slice::from_ref(&one),
        &[clause(Both, "x", Everywhere)]
    ));
    assert!(!is_less(
        std::slice::from_ref(&one),
        &[clause(Own, "y", Everywhere), one.clone()]
    ));
}

#[test]
fn only_conditions_of_the_function_are_shown_as_its_own() {
    let [x, y] = ["x", "y"].map(|one| clause(Own, one, Everywhere));
    let function = with(std::slice::from_ref(&x));
    assert!(are_shown_in(&[], &function));
    assert!(are_shown_in(std::slice::from_ref(&x.shown), &function));
    assert!(!are_shown_in(&[x.shown, y.shown], &function));
}

#[test]
fn the_report_gets_what_is_gone_and_what_is_new() {
    let [x, y, z] = ["x", "y", "z"].map(|one| clause(Own, one, Everywhere));
    let (before, after) = (with(&[x.clone(), y.clone()]), with(&[y, z.clone()]));
    let pair = Pair {
        before: &before,
        after: &after,
    };
    let change = weakened(pair).unwrap();
    assert_eq!((change.gone, change.new), (vec![x.shown], vec![z.shown]));
}
