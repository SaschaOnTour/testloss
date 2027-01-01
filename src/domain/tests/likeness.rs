//! How much two pieces of code have in common.

use crate::domain::likeness::{Lexicon, likeness, words};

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

/// Of sixteen words fourteen must be shared, so one of any three is, and the three that the fewest hold will do.
#[test]
fn only_who_has_one_of_the_rarest_words_is_looked_at() {
    let word = |rarity: usize| char::from(b'p' - u8::try_from(rarity).unwrap()).to_string();
    let pieces: Vec<_> = (0..16)
        .flat_map(|rarity| vec![word(rarity); rarity + 1])
        .collect();
    let lexicon = Lexicon::of(pieces.iter().map(String::as_str), 90);
    let all = (0..16).map(word).collect::<Vec<_>>().join(" ");
    assert_eq!(lexicon.sharing_a_rare_word(&words(&all)).len(), 1 + 2 + 3);
}
