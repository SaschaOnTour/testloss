//! Which places of a source the code never gets to.

use std::collections::BTreeMap;

// It reads the `ensures` beside it too.
use contracts::requires;

/// The stretches of a source that are reached and those that are not. One can stand within another, as a
/// function does in a branch that is never taken.
#[derive(Debug)]
pub(crate) struct Reach<P: Ord> {
    /// From where on it is which, up to the next place.
    changes: BTreeMap<P, bool>,
    /// What holds in the stretches that are still open, outermost first.
    open: Vec<bool>,
}

impl<P: Ord + Copy> Reach<P> {
    pub(crate) fn new() -> Self {
        Self {
            changes: BTreeMap::new(),
            open: Vec::new(),
        }
    }

    /// Whether the stretch at hand is reached.
    pub(crate) fn is_reached(&self) -> bool {
        self.open.last().is_none_or(|is_reached| *is_reached)
    }

    /// Begins a stretch within the one at hand, where the other thing holds.
    #[requires(is_reached != self.is_reached())]
    #[ensures(self.is_reached() == is_reached && self.gets_to(from) == is_reached)]
    pub(crate) fn enter(&mut self, from: P, is_reached: bool) {
        self.changes.insert(from, is_reached);
        self.open.push(is_reached);
    }

    /// Ends the last stretch that was begun, before this place.
    #[requires(!self.open.is_empty(), "a stretch is open")]
    #[ensures(self.gets_to(before) == self.is_reached())]
    pub(crate) fn leave(&mut self, before: P) {
        self.open.pop();
        let is_reached = self.is_reached();
        self.changes.insert(before, is_reached);
    }

    /// Whether the code gets to this place, as the innermost stretch around it says.
    pub(crate) fn gets_to(&self, place: P) -> bool {
        let last = self.changes.range(..=place).next_back();
        last.is_none_or(|(_, is_reached)| *is_reached)
    }
}
