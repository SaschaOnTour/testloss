//! Hands places out so that as many askers as possible get one that suits them.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use contracts::ensures;

/// Who has which place so far.
#[derive(Default)]
struct Given {
    place_of: BTreeMap<usize, usize>,
    holder_of: BTreeMap<usize, usize>,
    /// The places from which no exchange leads to a free one. That stays so to the end of the round,
    /// whatever is given in it.
    exhausted: BTreeSet<usize>,
}

/// The place that each asker gets. `wishes` names those that suit one, the best first. In each of the
/// `rounds` they are at least those of the one before, so that what suits best is given first.
///
/// This is the search for a largest matching along augmenting paths: who finds each place taken gets
/// one all the same if its holder, or the holder of the place that one could move to, finds another.
/// Whoever has got a place keeps one, so those that matter most come first.
#[ensures(ret.keys().all(|asker| *asker < askers))]
#[ensures(ret.values().collect::<BTreeSet<_>>().len() == ret.len())]
#[ensures(ret.iter().all(|(asker, place)| rounds.iter().any(|round| wishes(round, *asker).contains(place))))]
#[ensures(rounds.last().is_none_or(|last| nobody_stands_before_a_free_place(&ret, askers, |asker| wishes(last, asker))))]
pub(crate) fn matched<R>(
    askers: usize,
    rounds: &[R],
    wishes: impl Fn(&R, usize) -> Vec<usize>,
) -> BTreeMap<usize, usize> {
    let mut given = Given::default();
    for round in rounds {
        given.exhausted.clear();
        for asker in 0..askers {
            if !given.place_of.contains_key(&asker) {
                given.settle(asker, |asker| wishes(round, asker));
            }
        }
    }
    given.place_of
}

pub(super) fn nobody_stands_before_a_free_place(
    place_of: &BTreeMap<usize, usize>,
    askers: usize,
    wishes: impl Fn(usize) -> Vec<usize>,
) -> bool {
    let taken: BTreeSet<_> = place_of.values().collect();
    let mut left = (0..askers).filter(|asker| !place_of.contains_key(asker));
    left.all(|asker| wishes(asker).iter().all(|place| taken.contains(place)))
}

impl Given {
    fn settle(&mut self, asker: usize, wishes: impl Fn(usize) -> Vec<usize>) {
        let (free, asked_by) = self.search(asker, wishes);
        match free {
            Some(place) => self.move_up(place, &asked_by),
            None => self.exhausted.extend(asked_by.into_keys()),
        }
    }

    /// The nearest free place, and by whom each place on the way was asked for.
    fn search(
        &self,
        asker: usize,
        wishes: impl Fn(usize) -> Vec<usize>,
    ) -> (Option<usize>, BTreeMap<usize, usize>) {
        let mut asked_by = BTreeMap::new();
        let mut open = VecDeque::from([asker]);
        while let Some(asker) = open.pop_front() {
            for place in wishes(asker) {
                if self.exhausted.contains(&place) || asked_by.contains_key(&place) {
                    continue;
                }
                asked_by.insert(place, asker);
                match self.holder_of.get(&place) {
                    Some(holder) => open.push_back(*holder),
                    None => return (Some(place), asked_by),
                }
            }
        }
        (None, asked_by)
    }

    /// Gives the free place to whoever asked for it, the one that leaves to the next, and so on.
    fn move_up(&mut self, free: usize, asked_by: &BTreeMap<usize, usize>) {
        let mut next = Some(free);
        while let Some(place) = next {
            let asker = asked_by[&place];
            self.holder_of.insert(place, asker);
            next = self.place_of.insert(asker, place);
        }
    }
}
