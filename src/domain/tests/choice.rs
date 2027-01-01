//! What is said to be certain, held against every run there could be.

use super::small_inputs::lists;
use crate::domain::choice::{all, always_leaves, any, branches};
use crate::domain::function::Ignored;

const VALUES: [Option<bool>; 3] = [None, Some(false), Some(true)];

/// The conditions in every run: each unknown one holds in some and does not in others.
fn runs(conditions: &[Option<bool>]) -> Vec<Vec<bool>> {
    conditions.iter().fold(vec![Vec::new()], |runs, condition| {
        let values: Vec<_> = condition.map_or(vec![false, true], |value| vec![value]);
        let longer = |run: Vec<bool>| {
            let longer = values.iter().map(|value| [&run[..], &[*value]].concat());
            longer.collect::<Vec<_>>()
        };
        runs.into_iter().flat_map(longer).collect()
    })
}

/// What holds in every run, if it is the same in all.
fn certain(runs: &[Vec<bool>], holds: impl Fn(&[bool]) -> bool) -> Option<bool> {
    let first = holds(&runs[0]);
    runs.iter().all(|run| holds(run) == first).then_some(first)
}

fn left_out(is_reached: Option<bool>) -> Ignored {
    is_reached.map_or(Ignored::Sometimes, |is_reached| {
        if is_reached {
            Ignored::Never
        } else {
            Ignored::Always
        }
    })
}

#[test]
fn what_is_certain_is_what_holds_in_every_run() {
    let choices = lists(&VALUES, 4);
    assert_eq!(choices.len(), 1 + 3 + 9 + 27 + 81);
    for conditions in choices {
        let runs = runs(&conditions);
        assert_eq!(
            all(&conditions),
            certain(&runs, |run| !run.contains(&false))
        );
        assert_eq!(any(&conditions), certain(&runs, |run| run.contains(&true)));
        for (index, branch) in branches(&conditions).iter().enumerate() {
            let is_asked = certain(&runs, |run| !run[..index].contains(&true));
            let is_taken = certain(&runs, |run| {
                run.iter().position(|holds| *holds) == Some(index)
            });
            assert_eq!(
                branch.condition,
                left_out(is_asked),
                "{conditions:?} {index}"
            );
            assert_eq!(branch.body, left_out(is_taken), "{conditions:?} {index}");
        }
    }
}

#[test]
fn an_if_leaves_when_every_run_takes_a_branch_that_does() {
    for conditions in lists(&VALUES, 3) {
        let runs = runs(&conditions);
        for leaving in runs_of_length(conditions.len()) {
            let leaves = |run: &Vec<bool>| {
                let taken = run.iter().position(|holds| *holds);
                taken.is_some_and(|index| leaving[index])
            };
            let always = runs.iter().all(leaves);
            assert_eq!(
                always_leaves(&conditions, &leaving),
                always,
                "{conditions:?} {leaving:?}"
            );
        }
    }
}

fn runs_of_length(length: usize) -> Vec<Vec<bool>> {
    runs(&vec![None; length])
}
