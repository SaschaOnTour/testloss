//! How much two pieces of code have in common, by the words in them.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use contracts::{ensures, requires, test_ensures};

use super::multiset::Multiset;

/// The likeness of what is the same.
const ALL: usize = 100;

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
    let with_a_counterpart = 2 * one.shared(other);
    let all = one.len() + other.len();
    (ALL * with_a_counterpart).checked_div(all).unwrap_or(ALL)
}

/// Pieces of code to look up those that are at least so much like another.
pub(super) struct Lexicon<'a> {
    pieces: Vec<Multiset<&'a str>>,
    /// Which word stands in which piece.
    holders: BTreeMap<&'a str, Vec<usize>>,
    least: usize,
}

impl<'a> Lexicon<'a> {
    #[requires(0 < least && least <= ALL)]
    #[ensures(ret.least == least)]
    pub(super) fn of(pieces: impl IntoIterator<Item = &'a str>, least: usize) -> Self {
        let pieces: Vec<_> = pieces.into_iter().map(words).collect();
        let mut holders: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (place, piece) in pieces.iter().enumerate() {
            for (word, _) in piece.counts() {
                holders.entry(word).or_default().push(place);
            }
        }
        Self {
            pieces,
            holders,
            least,
        }
    }

    /// The places of the pieces that are so much like this one, the most alike first. One without any word
    /// is like none.
    #[ensures(ret.iter().all(|place| likeness(&words(code), &self.pieces[*place]) >= self.least))]
    #[ensures(ret.is_sorted_by_key(|place| Reverse(likeness(&words(code), &self.pieces[*place]))))]
    pub(super) fn alike(&self, code: &str) -> Vec<usize> {
        let piece = words(code);
        let places = self.sharing_a_rare_word(&piece).into_iter();
        let alike = places.map(|place| (Reverse(likeness(&piece, &self.pieces[place])), place));
        let mut alike: Vec<_> = alike
            .filter(|(Reverse(much), _)| *much >= self.least)
            .collect();
        alike.sort_unstable();
        alike.into_iter().map(|(_, place)| place).collect()
    }

    /// Who is so much alike shares so many of the words that not all of the rarest can be missing. In a large
    /// rebuild thousands are gone and as many are new, so not each can be held against each.
    #[test_ensures(piece.len() == 0 || (0..self.pieces.len()).all(|place| ret.contains(&place) || likeness(piece, &self.pieces[place]) < self.least))]
    pub(super) fn sharing_a_rare_word(&self, piece: &Multiset<&str>) -> BTreeSet<usize> {
        // A longer one has to share more, and a shorter one can share no more than it has.
        let shared = (self.least * piece.len()).div_ceil(2 * ALL - self.least);
        let mut may_be_missing = piece.len() - shared;
        let holders = |word: &str| self.holders.get(word).map_or(&[][..], Vec::as_slice);
        let mut rarest: Vec<_> = piece.counts().collect();
        rarest.sort_by_key(|(word, _)| holders(word).len());
        let mut places = BTreeSet::new();
        for (word, count) in rarest {
            places.extend(holders(word));
            match may_be_missing.checked_sub(count) {
                Some(left) => may_be_missing = left,
                None => break,
            }
        }
        places
    }
}
