//! The search for the best way to hand places out, held against every way there is.

use std::collections::BTreeMap;

use super::small_inputs::lists;
use crate::domain::matching::{matched, nobody_stands_before_a_free_place};

/// The most that can get a place, over every way to hand them out.
fn most(wishes: &[Vec<usize>], taken: &[usize]) -> usize {
    let Some((first, others)) = wishes.split_first() else {
        return 0;
    };
    let free = first.iter().filter(|place| !taken.contains(place));
    let given = free.map(|place| 1 + most(others, &[taken, &[*place]].concat()));
    given.chain([most(others, taken)]).max().unwrap_or_default()
}

#[test]
fn as_many_get_a_place_as_at_all_possible() {
    let wishes = [
        vec![],
        vec![0],
        vec![1],
        vec![0, 1],
        vec![1, 0],
        vec![0, 2],
        vec![1, 2],
    ];
    let all = lists(&wishes, 5);
    for wishes in &all {
        let given = matched(wishes.len(), &[1], |_, asker| wishes[asker].clone());
        assert_eq!(given.len(), most(wishes, &[]), "{wishes:?}");
    }
    assert_eq!(all.len(), 19_608);
}

#[test]
fn whoever_comes_first_gets_the_best_place_and_moves_only_for_another() {
    let given = |wishes: &[Vec<usize>]| {
        let given = matched(wishes.len(), &[1], |_, asker| wishes[asker].clone());
        given.into_iter().collect::<Vec<_>>()
    };
    assert_eq!(given(&[vec![1, 0], vec![0, 1]]), [(0, 1), (1, 0)]);
    assert_eq!(given(&[vec![1, 0], vec![1]]), [(0, 0), (1, 1)]);
    assert_eq!(given(&[vec![0], vec![0]]), [(0, 0)]);
    assert_eq!(
        given(&[vec![0, 1], vec![1, 2], vec![0]]),
        [(0, 1), (1, 2), (2, 0)]
    );
}

#[test]
fn whoever_stands_before_a_free_place_was_overlooked() {
    let wishes = |asker: usize| vec![vec![0], vec![0, 1], vec![]][asker].clone();
    let is_right = |given: &[(usize, usize)]| {
        let given: BTreeMap<_, _> = given.iter().copied().collect();
        nobody_stands_before_a_free_place(&given, 3, wishes)
    };
    assert!(is_right(&[(0, 0), (1, 1)]));
    assert!(is_right(&[(1, 0)]));
    assert!(!is_right(&[(0, 0)]));
    assert!(!is_right(&[(1, 1)]));
    assert!(!is_right(&[]));
}

/// Each that finds none asks everybody, but only the first of them.
#[test]
fn thousands_that_want_the_same_places_are_served_in_order() {
    let given = matched(2_000, &[1], |_, _| (0..500).collect());
    let in_order: BTreeMap<_, _> = (0..500).map(|place| (place, place)).collect();
    assert_eq!(given, in_order);
}

/// Who was in the way in a round may find another place in the next one.
#[test]
fn a_place_that_nobody_could_leave_is_looked_at_again_in_the_next_round() {
    let wishes = |is_last: &bool, asker: usize| match (asker, is_last) {
        (0, true) => vec![0, 1],
        _ => vec![0],
    };
    let given = matched(2, &[false, true], wishes);
    assert_eq!(given.into_iter().collect::<Vec<_>>(), [(0, 1), (1, 0)]);
}
