//! The search for room in a new function that others stand in already (INV-11).

use std::collections::BTreeSet;

use crate::domain::joins::{
    Claims, extended, holds_what_it_stands_for, no_place_is_wanted_twice, nobody_finds_room,
};
use crate::domain::multiset::Multiset;

fn sets(all: &[&[&'static str]]) -> Vec<Multiset<&'static str>> {
    all.iter()
        .map(|texts| texts.iter().copied().collect())
        .collect()
}

#[test]
fn a_claim_needs_all_it_stands_for_to_be_there() {
    let (old, new) = (sets(&[&["x"], &["x"]]), sets(&[&["x"], &["x", "x"]]));
    let holds = |claims: &[(usize, usize)]| {
        holds_what_it_stands_for(&claims.iter().copied().collect(), &old, &new)
    };
    assert!(holds(&[(0, 0), (1, 1)]));
    assert!(holds(&[(0, 1), (1, 1)]));
    assert!(!holds(&[(0, 0), (1, 0)]));
}

#[test]
fn whoever_could_still_join_one_has_been_passed_over() {
    let (old, new) = (sets(&[&["x"], &["y"]]), sets(&[&["x", "y"], &["y"]]));
    let fits = [vec![0], vec![0, 1]];
    let nobody = |claims: &[(usize, usize)]| {
        nobody_finds_room(&claims.iter().copied().collect(), &old, &new, &fits)
    };
    assert!(nobody(&[(0, 0), (1, 0)]));
    assert!(!nobody(&[(1, 0)]));
    assert!(!nobody(&[(0, 0)]));
    // One that holds all it asserts does not fit it all the same.
    let fits = [vec![], vec![1]];
    assert!(nobody_finds_room(
        &Claims::from([(1, 1)]),
        &old,
        &new,
        &fits
    ));
}

#[test]
fn two_that_can_want_the_same_place_belong_together() {
    let fits = [vec![0], vec![0, 1], vec![2]];
    assert!(no_place_is_wanted_twice(&[vec![0, 1], vec![2]], &fits));
    assert!(no_place_is_wanted_twice(&[vec![0, 1, 2]], &fits));
    assert!(!no_place_is_wanted_twice(&[vec![0], vec![1, 2]], &fits));
}

/// Only whoever holds what is missing has to go, and the others need not be looked at again: there may be
/// more of them than there are tries.
#[test]
fn room_is_made_by_those_alone_who_hold_what_is_missing() {
    const CROWD: usize = 2_000;
    let one = Multiset::from_iter(["x"]);
    let mut old = vec![one; CROWD];
    old.extend(sets(&[&["y"], &["x", "y"]]));
    let wide = ["x"].repeat(CROWD + 1).into_iter().chain(["y"]);
    let new = [wide.collect(), Multiset::from_iter(["y"])];
    let mut fits = vec![vec![0]; CROWD];
    fits.extend([vec![0, 1], vec![0]]);
    let claims: Claims = (0..=CROWD).map(|index| (index, 0)).collect();
    let found = extended(claims, &BTreeSet::new(), (&old, &new), &fits);
    assert_eq!(found.len(), CROWD + 2);
    assert_eq!((found[&CROWD], found[&(CROWD + 1)]), (1, 0));
}
