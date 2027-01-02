//! Which vanished function stands in which new one.

use std::collections::BTreeSet;
use std::hint::black_box;

use super::{WAYS, each_two, function, in_each_way, lists};
use crate::domain::function::Function;
use crate::domain::joins::{Claims, extended};
use crate::domain::matching::matched;
use crate::domain::multiset::Multiset;
use crate::domain::renames::{Known, find};

#[test]
fn every_two_small_multisets_keep_their_contracts() {
    let items = ["a", "b", "c"];
    let seen = each_two(&lists(&items, 3), |one, other| {
        let mut one: Multiset<_> = one.iter().copied().collect();
        let counted: Multiset<_> = other.iter().copied().collect();
        one.shared(&counted);
        one.contain(&counted);
        one.clone().take_out(&counted);
        for item in other {
            one.remove(item);
        }
    });
    assert_eq!(seen, 40 * 40);
}

/// Every three askers with every two rounds of wishes, of which the second adds to the first.
#[test]
fn every_way_to_wish_for_two_places_keeps_the_contract_of_the_matching() {
    let wishes = [&[][..], &[0], &[1], &[0, 1], &[1, 0]];
    let seen = each_two(&lists(&wishes, 3), |first, more| {
        let suiting = |is_last: &bool, asker: usize| {
            let more = more.get(asker).filter(|_| *is_last).copied();
            [first[asker], more.unwrap_or_default()].concat()
        };
        black_box(matched(first.len(), &[false, true], suiting));
    });
    assert_eq!(seen, 156 * 156);
}

/// The first of them has a claim already, which it may keep or not.
#[test]
fn every_few_functions_that_join_others_keep_the_contracts_of_the_search() {
    let old = [&["x"][..], &["y"], &["x", "y"], &["x", "x"]];
    let new = [&["x"][..], &["x", "y"], &["x", "x", "y"]];
    let set = |texts: &&[&'static str]| texts.iter().copied().collect::<Multiset<_>>();
    let sets = |lists: Vec<Vec<&[&'static str]>>| {
        let sets = lists.iter().map(|list| list.iter().map(set).collect());
        sets.collect::<Vec<Vec<_>>>()
    };
    let (olds, news) = (sets(lists(&old, 4)), sets(lists(&new, 2)));
    for old in &olds {
        for new in &news {
            let places = |old| {
                (0..new.len())
                    .filter(|place| new[*place].contain(old))
                    .collect()
            };
            let fits: Vec<Vec<usize>> = old.iter().map(places).collect();
            let first = fits.first().and_then(|places| places.first());
            let claims: Claims = first.map(|place| (0, *place)).into_iter().collect();
            let fixed: BTreeSet<_> = claims.keys().copied().collect();
            let nobody = BTreeSet::new();
            extended(Claims::new(), &nobody, (old, new), &fits);
            extended(claims.clone(), &nobody, (old, new), &fits);
            extended(claims, &fixed, (old, new), &fits);
        }
    }
    assert_eq!((olds.len(), news.len()), (341, 13));
}

/// Tests that assert these things, in each state, where an equal body is one thing and equal assertions
/// are another.
#[test]
fn every_few_vanished_functions_keep_the_contracts_of_the_renames() {
    let asserting = [&[][..], &["x"], &["x", "y"]].map(|texts| function("a", true, texts));
    let states = in_each_way(&asserting, &WAYS[..2], |f, way| f.ignored = way);
    let states = in_each_way(&states, &["", "z"], |f, more| f.body.push_str(more));
    let seen = each_two(&lists(&states, 2), |vanished: &Vec<Function>, new| {
        let [vanished, new] = [vanished, new].map(|all| all.iter().collect::<Vec<_>>());
        black_box(find(&vanished, &new, &Known::of(&vanished)));
    });
    assert_eq!(seen, 157 * 157);
}
