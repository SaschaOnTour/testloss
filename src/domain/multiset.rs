//! Lists in which a thing counts as often as it stands there.

use std::collections::BTreeMap;

use contracts::ensures;

/// How often each thing is there.
#[derive(Clone, Debug, Default)]
pub(crate) struct Multiset<'a>(BTreeMap<&'a str, usize>);

impl<'a> FromIterator<&'a str> for Multiset<'a> {
    fn from_iter<I: IntoIterator<Item = &'a str>>(items: I) -> Self {
        let mut counts = BTreeMap::new();
        for item in items {
            *counts.entry(item).or_default() += 1;
        }
        Self(counts)
    }
}

impl Multiset<'_> {
    /// How many there are.
    pub(crate) fn len(&self) -> usize {
        self.0.values().sum()
    }

    /// How many of `self` have a counterpart in `other` (INV-11).
    #[ensures(ret <= self.len() && ret <= other.len())]
    pub(crate) fn shared(&self, other: &Self) -> usize {
        let counterparts = |item: &&str| other.0.get(item).copied().unwrap_or(0);
        self.0
            .iter()
            .map(|(item, count)| counterparts(item).min(*count))
            .sum()
    }

    pub(crate) fn holds(&self, item: &str) -> bool {
        self.0.get(item).is_some_and(|count| *count > 0)
    }

    /// Takes one `item` out and says whether there was one (INV-11).
    #[ensures(ret == old(self.holds(item)))]
    #[ensures(self.len() + usize::from(ret) == old(self.len()))]
    pub(crate) fn remove(&mut self, item: &str) -> bool {
        let count = self.0.get_mut(item).filter(|count| **count > 0);
        count.map(|count| *count -= 1).is_some()
    }
}
