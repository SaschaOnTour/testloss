//! Lists in which a thing counts as often as it stands there.

use std::collections::BTreeMap;

use contracts::ensures;

/// How often each thing is there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Multiset<T: Ord>(BTreeMap<T, usize>);

impl<T: Ord> FromIterator<T> for Multiset<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let mut counts = BTreeMap::new();
        for item in items {
            *counts.entry(item).or_default() += 1;
        }
        Self(counts)
    }
}

impl<T: Ord + Copy> Multiset<T> {
    /// Takes all of `others` out that are there.
    #[ensures(self.len() + old(self.shared(others)) == old(self.len()))]
    #[ensures(others.0.iter().all(|(item, count)| self.count(*item) == old(self.clone()).count(*item).saturating_sub(*count)))]
    pub(crate) fn take_out(&mut self, others: &Self) {
        for (item, count) in &others.0 {
            let left = self.0.entry(*item).or_default();
            *left = left.saturating_sub(*count);
        }
    }

    /// Puts all of `others` in.
    #[ensures(self.len() == old(self.len()) + others.len() && self.contain(others))]
    pub(crate) fn add(&mut self, others: &Self) {
        for (item, count) in &others.0 {
            *self.0.entry(*item).or_default() += count;
        }
    }

    /// How many there are.
    pub(crate) fn len(&self) -> usize {
        self.0.values().sum()
    }

    /// How many of `self` have a counterpart in `other` (INV-11).
    #[ensures(ret <= self.len() && ret <= other.len())]
    pub(crate) fn shared(&self, other: &Self) -> usize {
        let counts = self.0.iter();
        counts
            .map(|(item, count)| other.count(*item).min(*count))
            .sum()
    }

    /// How often it is there.
    pub(crate) fn count(&self, item: T) -> usize {
        self.0.get(&item).copied().unwrap_or(0)
    }

    pub(crate) fn holds(&self, item: T) -> bool {
        self.count(item) > 0
    }

    /// Whether all of `others` are among them.
    #[ensures(ret == (others.shared(self) == others.len()))]
    pub(crate) fn contain(&self, others: &Self) -> bool {
        let mut others = others.counts();
        others.all(|(item, count)| self.count(item) >= count)
    }

    /// Whether they have an item in common.
    #[ensures(ret == (self.shared(other) > 0))]
    pub(crate) fn meets(&self, other: &Self) -> bool {
        self.counts()
            .any(|(item, _)| self.holds(item) && other.holds(item))
    }

    /// Each item once, with how often it is there.
    pub(crate) fn counts(&self) -> impl Iterator<Item = (T, usize)> {
        self.0.iter().map(|(item, count)| (*item, *count))
    }

    /// Takes one `item` out and says whether there was one (INV-11).
    #[ensures(ret == old(self.holds(item)))]
    #[ensures(self.len() + usize::from(ret) == old(self.len()))]
    pub(crate) fn remove(&mut self, item: T) -> bool {
        let count = self.0.get_mut(&item).filter(|count| **count > 0);
        count.map(|count| *count -= 1).is_some()
    }
}
