//! How much two pieces of code have in common, by the words in them.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use contracts::{ensures, requires, test_ensures};

use super::multiset::Multiset;

/// The likeness of what is the same.
pub(super) const ALL: usize = 100;

/// The names, numbers and words of a piece of code. Signs say little: all code has the same few.
pub(super) fn words(code: &str) -> Multiset<&str> {
    let words = code.split(|sign: char| !sign.is_alphanumeric() && sign != '_');
    words.filter(|word| !word.is_empty()).collect()
}

/// Of a hundred words in both together, how many have a counterpart on the other side.
#[ensures(ret <= ALL)]
#[ensures((one == other) == (ret == ALL))]
#[ensures(ret == 0 || one == other || one.meets(other))]
pub(super) fn likeness(one: &Multiset<&str>, other: &Multiset<&str>) -> usize {
    of_a_hundred(one.shared(other), one.len() + other.len())
}

/// How many of a hundred have a counterpart, if so many of one side have one among `all` of both.
fn of_a_hundred(shared: usize, all: usize) -> usize {
    (ALL * 2 * shared).checked_div(all).unwrap_or(ALL)
}

/// Pieces of code to look up those that are at least so much like another. In a large rebuild thousands are
/// gone and as many are new, so the words that two share are counted along the words and not pair by pair.
pub(super) struct Lexicon<'a> {
    /// How many words each piece has.
    pub(super) sizes: Vec<usize>,
    /// The pieces in which a word stands, each with how often.
    pub(super) holders: BTreeMap<&'a str, Vec<(usize, usize)>>,
    pub(super) least: usize,
}

impl<'a> Lexicon<'a> {
    #[requires(0 < least && least <= ALL)]
    #[ensures(ret.least == least && ret.sizes.len() == pieces.len())]
    #[test_ensures((0..pieces.len()).all(|place| ret.piece(place) == words(pieces[place])))]
    pub(super) fn of(pieces: &[&'a str], least: usize) -> Self {
        let pieces: Vec<_> = pieces.iter().map(|piece| words(piece)).collect();
        let mut holders: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (place, piece) in pieces.iter().enumerate() {
            for (word, count) in piece.counts() {
                holders.entry(word).or_default().push((place, count));
            }
        }
        Self {
            sizes: pieces.iter().map(Multiset::len).collect(),
            holders,
            least,
        }
    }

    /// How much the pieces are like this one, each with its place, if it is enough. The most alike come
    /// first. One without any word is like none.
    #[test_ensures(super::tests::plain::are_alike(&ret, self, &words(code)))]
    pub(super) fn alike(&self, code: &str) -> Vec<(Reverse<usize>, usize)> {
        let piece = words(code);
        let mut shared = vec![0; self.sizes.len()];
        for (word, count) in piece.counts() {
            for (place, there) in self.holders.get(word).into_iter().flatten() {
                shared[*place] += count.min(*there);
            }
        }
        let size = piece.len();
        let places = shared.iter().zip(&self.sizes).enumerate();
        let places = places.filter(|(_, (shared, _))| **shared > 0);
        let places = places.map(|(place, (shared, other))| {
            let much = of_a_hundred(*shared, size + other);
            (Reverse(much), place)
        });
        let mut alike: Vec<_> = places
            .filter(|(Reverse(much), _)| *much >= self.least)
            .collect();
        alike.sort_unstable();
        alike
    }
}
