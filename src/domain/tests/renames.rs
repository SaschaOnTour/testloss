//! The search for renames, held against the best that any search could find.

use super::small_inputs::lists;
use super::{assertion, test};
use crate::domain::function::Function;
use crate::domain::multiset::Multiset;
use crate::domain::pairing::Pair;
use crate::domain::renames::{find, none_is_claimed_twice};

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

/// How many of the `old` ones can have a new function each to themselves: the most, over every way to
/// hand the new ones out.
fn most(old: &[&[&str]], new: &[&[&str]]) -> usize {
    let Some((first, others)) = old.split_first() else {
        return 0;
    };
    let given = (0..new.len()).filter_map(|index| {
        let mut left: Multiset<_> = new[index].iter().copied().collect();
        let holds_all = first.iter().all(|text| left.remove(text));
        let rest = [&new[..index], &new[index + 1..]].concat();
        holds_all.then(|| 1 + most(others, &rest))
    });
    given.chain([most(others, new)]).max().unwrap_or_default()
}

/// That one new function can stand for several old ones may only add renames.
#[test]
fn no_way_to_hand_the_new_functions_out_gives_more_renames() {
    let old: [&[&str]; 5] = [&["x"], &["y"], &["x", "y"], &["x", "x"], &["x", "z"]];
    let new: [&[&str]; 4] = [&["x"], &["x", "y"], &["x", "y", "z"], &["x", "x", "y", "p"]];
    let (olds, news) = (lists(&old, 3), lists(&new, 3));
    for old in &olds {
        let before = asserting("old", old);
        for new in &news {
            let after = asserting("new", new);
            let (before, after): (Vec<_>, Vec<_>) =
                (before.iter().collect(), after.iter().collect());
            let found = find(&before, &after).pairs.len();
            assert!(found >= most(old, new), "{old:?} {new:?}");
        }
    }
    assert_eq!((olds.len(), news.len()), (156, 85));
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
    let pairs = find(&before, &after).pairs.into_iter();
    let lines = pairs.map(|pair| (pair.before.place.line, pair.after.place.line));
    lines.collect()
}

#[test]
fn where_not_all_find_one_the_function_that_asserts_most_does() {
    let before = asserting("old", &[&["x"], &["x", "y"], &["y"]]);
    let after = asserting("new", &[&["x", "y"]]);
    assert_eq!(found(&before, &after), [(1, 0)]);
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
