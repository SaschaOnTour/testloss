//! Which of several functions of one name are the same one.

use super::test;
use crate::domain::function::{Called, Function, Ignored, Often};
use crate::domain::pairing::{Pair, is_related, pair, related};

/// The pairs, each as the lines of its two functions.
fn pairs(before: &[Function], after: &[Function]) -> Vec<(usize, usize)> {
    let (before, after): (Vec<_>, Vec<_>) = (before.iter().collect(), after.iter().collect());
    let pairs = pair(&before, &after).pairs.into_iter();
    let mut pairs: Vec<_> = pairs
        .map(|pair| (pair.before.place.line, pair.after.place.line))
        .collect();
    pairs.sort_unstable();
    pairs
}

/// One of several tests that differ in nothing but their place.
fn same(file: &str, line: usize) -> Function {
    Function {
        body: "body".to_owned(),
        ..test("a", file, line, &["x"])
    }
}

#[test]
fn of_two_that_moved_each_is_paired_with_the_one_in_its_state() {
    let states: [fn(&mut Function); 5] = [
        |f| f.ignored = Ignored::Always,
        |f| f.left_out.ignored = Ignored::Always,
        |f| f.called = Called::No(String::new()),
        |f| f.should_panic = Often::Always,
        |f| f.cases = 2,
    ];
    for state in states {
        let [plain, mut set] = [1, 2].map(|line| same("old", line));
        state(&mut set);
        let moved = |function: &Function, line| {
            let mut function = function.clone();
            function.place.file = "new".to_owned();
            function.place.line = line;
            function
        };
        let before = [plain.clone(), set.clone()];
        let turned = [moved(&set, 1), moved(&plain, 2)];
        assert_eq!(pairs(&before, &turned), [(1, 2), (2, 1)]);
        let straight = [moved(&plain, 1), moved(&set, 2)];
        assert_eq!(pairs(&before, &straight), [(1, 1), (2, 2)]);
    }
}

#[test]
fn a_function_that_stayed_is_the_same_whatever_became_of_its_state() {
    let [one, two] = [("one", 1), ("two", 2)].map(|(file, line)| same(file, line));
    let ignored = |function: &Function| Function {
        ignored: Ignored::Always,
        ..function.clone()
    };
    let before = [one.clone(), ignored(&two)];
    let after = [ignored(&one), two];
    assert_eq!(pairs(&before, &after), [(1, 1), (2, 2)]);
}

#[test]
fn shared_assertions_go_before_an_equal_state_and_that_before_the_order() {
    let numbered = |texts: [&str; 2], is_ignored: [bool; 2]| {
        [0, 1].map(|index| Function {
            ignored: if is_ignored[index] {
                Ignored::Always
            } else {
                Ignored::Never
            },
            ..test("a", "a", index, &[texts[index]])
        })
    };
    let changed = |functions: [Function; 2]| {
        functions.map(|function| Function {
            body: format!("{} changed", function.body),
            ..function
        })
    };
    let before = numbered(["x", "y"], [true, false]);
    let now_ignored = changed(numbered(["y", "z"], [true, true]));
    assert_eq!(pairs(&before, &now_ignored), [(0, 1), (1, 0)]);
    for texts in [["x", "x"], ["p", "q"]] {
        let turned = changed(numbered(texts, [false, true]));
        let before = numbered(["x", "x"], [true, false]);
        assert_eq!(pairs(&before, &turned), [(0, 1), (1, 0)]);
    }
}

#[test]
fn what_is_more_alike_goes_first_and_then_what_stands_first() {
    let bodies = |bodies: [&str; 3]| {
        let mut line = 0;
        bodies.map(|body| {
            line += 1;
            let assertions: Vec<_> = body.split(' ').collect();
            let mut function = test("a", &format!("{line}{}", body.len()), line, &assertions);
            body.clone_into(&mut function.body);
            function
        })
    };
    let before = bodies(["x y z", "p q", "r"]);
    let after = bodies(["p", "x y q", "p q s"]);
    assert_eq!(pairs(&before, &after), [(1, 2), (2, 3), (3, 1)]);
    let nothing_in_common = bodies(["1", "2", "3"]);
    assert_eq!(pairs(&before, &nothing_in_common), [(1, 1), (2, 2), (3, 3)]);
}

#[test]
fn an_assertion_is_shared_only_as_often_as_both_have_it() {
    let one = |line, texts: &[&str]| test("a", "a", line, texts);
    let before = [one(1, &["x", "y"])];
    let after = [one(2, &["x", "x", "x"]), one(3, &["x", "y"])];
    assert_eq!(pairs(&before, &after.map(moved)), [(1, 3)]);
    let before = [one(1, &["x", "x", "x"])];
    let after = [one(2, &["x", "y"]), one(3, &["x", "x"])];
    assert_eq!(pairs(&before, &after.map(moved)), [(1, 3)]);
}

fn moved(function: Function) -> Function {
    Function {
        body: format!("{} changed", function.body),
        ..function
    }
}

/// Before, every two of one name were compared, which took more memory than the rest together.
#[test]
fn thousands_of_one_name_that_all_moved_are_paired_in_order() {
    let of_file = |file: &str| -> Vec<_> {
        let lines = 0..5_000;
        lines
            .map(|line| Function {
                is_test: false,
                has_test_attribute: false,
                body: "Self".to_owned(),
                ..test("new", file, line, &[])
            })
            .collect()
    };
    let in_order: Vec<_> = (0..5_000).map(|line| (line, line)).collect();
    assert_eq!(pairs(&of_file("old"), &of_file("new")), in_order);
}

#[test]
fn only_a_body_or_an_assertion_makes_two_related() {
    let old = one_with("old", &["x", "y"]);
    for (new, expected) in [
        (one_with("old", &[]), true),
        (one_with("new", &["y", "z"]), true),
        (one_with("new", &["z"]), false),
        (one_with("new", &[]), false),
    ] {
        let both = Pair {
            before: &old,
            after: &new,
        };
        assert_eq!(is_related(both), expected, "{new:?}");
        let found = related(&[&old], &[&new]);
        assert_eq!(found.pairs.len(), usize::from(expected), "{new:?}");
    }
}

fn one_with(body: &str, assertions: &[&str]) -> Function {
    Function {
        body: body.to_owned(),
        ..test("a", "a", 1, assertions)
    }
}

/// Many tests have `assert!(result.is_ok())`, so one assertion does not say where a test went.
#[test]
fn a_single_assertion_elsewhere_is_no_reason_to_leave_the_place() {
    let old = [one_with("old", &["x"])];
    let emptied = one_with("new", &[]);
    let mut elsewhere = one_with("other", &["x"]);
    elsewhere.place.line = 2;
    let in_another_file = |mut function: Function| {
        function.place.file = "b".to_owned();
        function
    };
    let in_another_module = |mut function: Function| {
        function.modules = vec!["m".to_owned()];
        function
    };
    for other in [
        in_another_file(elsewhere.clone()),
        in_another_module(elsewhere.clone()),
        in_another_file(in_another_module(elsewhere.clone())),
    ] {
        assert_eq!(
            pairs(&old, &[emptied.clone(), other.clone()]),
            [(1, 1)],
            "{other:?}"
        );
    }
    let several = [one_with("old", &["x", "y"])];
    let mut moved = in_another_file(elsewhere);
    moved.assertions = one_with("", &["x", "y", "z"]).assertions;
    assert_eq!(pairs(&several, &[emptied, moved]), [(1, 2)]);
}
