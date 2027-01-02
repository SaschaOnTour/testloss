//! The search for renames, held against the best that any search could find.

use super::small_inputs::lists;
use super::{assertion, test};
use crate::domain::function::{Function, Ignored};
use crate::domain::multiset::Multiset;
use crate::domain::pairing::Pair;
use crate::domain::renames::{Known, find, none_is_claimed_twice};

/// Functions that assert these things, each with a body of its own.
fn asserting(name: &str, all: &[&[&str]]) -> Vec<Function> {
    let numbered = all.iter().enumerate();
    let functions = numbered.map(|(line, assertions)| Function {
        body: format!("{name}{line}"),
        assertions: assertions.iter().map(|text| assertion(text)).collect(),
        ..test(name, "a", line, &[])
    });
    functions.collect()
}

/// How many of the `old` ones can find what they assert in a new function, where each assertion there
/// stands for one: the most, over every way to hand them out.
fn most(old: &[&[&str]], new: &[Multiset<&str>]) -> usize {
    let Some((first, others)) = old.split_first() else {
        return 0;
    };
    let given = (0..new.len()).filter_map(|index| {
        let mut new = new.to_vec();
        let holds_all = first.iter().all(|text| new[index].remove(text));
        holds_all.then(|| 1 + most(others, &new))
    });
    given.chain([most(others, new)]).max().unwrap_or_default()
}

fn renames(old: &[&[&str]], new: &[&[&str]]) -> usize {
    let (before, after) = (asserting("old", old), asserting("new", new));
    let (before, after): (Vec<_>, Vec<_>) = (before.iter().collect(), after.iter().collect());
    find(&before, &after, &Known::of(&[])).pairs.len()
}

fn held_against_every_way(olds: &[Vec<&[&str]>], news: &[Vec<&[&str]>]) {
    for old in olds {
        for new in news {
            let free: Vec<Multiset<_>> = new
                .iter()
                .map(|new| new.iter().copied().collect())
                .collect();
            assert_eq!(renames(old, new), most(old, &free), "{old:?} {new:?}");
        }
    }
}

/// So no order of the functions can give more or fewer, either.
#[test]
fn no_way_to_hand_the_new_functions_out_gives_more_renames() {
    let old: [&[&str]; 5] = [&["x"], &["y"], &["x", "y"], &["x", "x"], &["x", "z"]];
    let new: [&[&str]; 4] = [&["x"], &["x", "y"], &["x", "y", "z"], &["x", "x", "y", "p"]];
    let (olds, news) = (lists(&old, 3), lists(&new, 3));
    held_against_every_way(&olds, &news);
    assert_eq!((olds.len(), news.len()), (156, 85));
}

/// Here several have to join one, and who comes first can take what another needs.
#[test]
fn no_way_to_join_several_in_one_gives_more_renames() {
    let pairs: [&[&str]; 6] = [
        &["x", "y"],
        &["x", "z"],
        &["y", "w"],
        &["z", "w"],
        &["x", "x"],
        &["w"],
    ];
    let wide: [&[&str]; 4] = [
        &["x", "y", "z", "v"],
        &["x", "y", "z", "w"],
        &["x", "x", "y", "w"],
        &["w", "w", "z", "y"],
    ];
    let with = |lists: Vec<Vec<&'static [&'static str]>>, length: usize| {
        let long = lists.into_iter().filter(|list| list.len() == length);
        long.collect::<Vec<_>>()
    };
    let (olds, news) = (with(lists(&pairs, 4), 4), with(lists(&wide, 2), 2));
    held_against_every_way(&olds, &news);
    assert_eq!((olds.len(), news.len()), (1_296, 16));
}

#[test]
fn two_that_need_the_same_assertion_cannot_have_one_new_function() {
    let before = asserting("old", &[&["x"], &["x"], &["y"]]);
    let after = asserting("new", &[&["x", "y"], &["x", "x"]]);
    let pair = |old: usize, new: usize| Pair {
        before: &before[old],
        after: &after[new],
    };
    assert!(none_is_claimed_twice(&[]));
    assert!(none_is_claimed_twice(&[pair(0, 0), pair(2, 0)]));
    assert!(none_is_claimed_twice(&[pair(0, 1), pair(1, 1)]));
    assert!(none_is_claimed_twice(&[pair(0, 0), pair(1, 1)]));
    assert!(!none_is_claimed_twice(&[pair(0, 0), pair(1, 0)]));
    assert!(!none_is_claimed_twice(&[pair(2, 0), pair(2, 1)]));
}

/// The renames, each as the lines of its two functions.
fn found(before: &[Function], after: &[Function]) -> Vec<(usize, usize)> {
    let (before, after): (Vec<_>, Vec<_>) = (before.iter().collect(), after.iter().collect());
    let pairs = find(&before, &after, &Known::of(&[])).pairs.into_iter();
    let lines = pairs.map(|pair| (pair.before.place.line, pair.after.place.line));
    lines.collect()
}

#[test]
fn where_not_all_find_one_the_function_that_asserts_most_does() {
    let after = asserting("new", &[&["x", "y"]]);
    let before = asserting("old", &[&["x"], &["x", "y"]]);
    assert_eq!(found(&before, &after), [(1, 0)]);
    // Two that have room together go before it.
    let before = asserting("old", &[&["x"], &["x", "y"], &["y"]]);
    assert_eq!(found(&before, &after), [(0, 0), (2, 0)]);
}

/// An equal body is no reason to take the place of one that would lose nothing there.
#[test]
fn whoever_loses_nothing_in_a_new_function_goes_before_one_that_does() {
    let with = |line, body: &str, texts: &[&str], ignored| Function {
        ignored,
        body: body.to_owned(),
        ..test("a", "a", line, texts)
    };
    let (never, always) = (Ignored::Never, Ignored::Always);
    let before = [with(0, "b", &["x"], always), with(1, "b", &["x"], never)];
    assert_eq!(found(&before, &[with(0, "b", &["x"], never)]), [(1, 0)]);
    // So it is where one joins another.
    let before = [
        with(0, "b", &["x", "y"], always),
        with(1, "c", &["x", "z"], never),
        with(2, "d", &["x"], never),
    ];
    let after = [
        with(0, "e", &["x", "y", "x"], always),
        with(1, "f", &["x", "z", "x"], never),
    ];
    assert_eq!(found(&before, &after), [(0, 0), (1, 1), (2, 1)]);
}

#[test]
fn of_two_that_assert_as_much_the_first_goes_first() {
    let before = asserting("old", &[&["x"], &["x"]]);
    assert_eq!(found(&before, &asserting("new", &[&["x"]])), [(0, 0)]);
}

/// Each of the new functions is a better match than those that stand before it.
#[test]
fn the_nearest_of_several_new_functions_is_the_renamed_one() {
    let calls = |all: &[&str]| all.iter().map(|call| (*call).to_owned()).collect();
    let one = |file: &str, line, texts: &[&str], called: &[&str]| Function {
        calls: calls(called),
        ..test("new", file, line, texts)
    };
    let before = [one("a", 0, &["x"], &["f", "g"])];
    let after = [
        one("b", 1, &["x"], &["f", "g"]),
        one("a", 2, &["x"], &["h", "i", "j"]),
        one("a", 3, &["x"], &["f"]),
        one("a", 4, &["x", "y", "z"], &["f", "g"]),
        one("a", 5, &["x", "y"], &["f", "g"]),
    ];
    for count in 1..=after.len() {
        assert_eq!(found(&before, &after[..count]), [(0, count)]);
    }
}

/// So many want the same that the search gives up, and that takes neither long nor more stack than a
/// thread has.
#[test]
fn a_crowd_that_wants_one_new_function_is_told_so_in_time() {
    let crowd: Vec<&[&str]> = vec![&["x"]; 12_000];
    assert_eq!(renames(&crowd, &[&["x", "x", "y"]]), 2);
}
