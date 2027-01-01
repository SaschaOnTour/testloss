//! How much two pieces of code have in common.

use crate::domain::likeness::{likeness, words};

fn between(one: &str, other: &str) -> usize {
    likeness(&words(one), &words(other))
}

#[test]
fn of_a_hundred_words_so_many_have_a_counterpart() {
    for (one, other, expected) in [
        ("", "", 100),
        ("a", "", 0),
        ("a b", "b a", 100),
        ("a b", "a c", 50),
        ("a a", "a", 66),
        ("a b c", "a b c d", 85),
    ] {
        assert_eq!(between(one, other), expected, "{one} {other}");
        assert_eq!(between(other, one), expected, "{one} {other}");
    }
}

#[test]
fn signs_part_words_and_are_none() {
    assert_eq!(between("f(a_1, \"b c\");", "f a_1 b c"), 100);
    assert_eq!(between("a_1", "a 1"), 0);
}
