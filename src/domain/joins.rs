//! How many vanished functions find all they assert among the assertions of the new ones, of which each
//! stands for one old one only.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::once;
use std::ops::Range;

use contracts::{ensures, requires};

use super::multiset::Multiset;

/// The new function that each of the vanished ones became, by their places in the two lists.
pub(crate) type Claims = BTreeMap<usize, usize>;

/// How many steps are tried in each group of functions that compete with each other. To find the best way
/// in any case takes far too long in a large group, so there it is the best that was found by then. In
/// hundreds of random groups of up to twelve a hundred times as many found no better one. Each step takes
/// one before the search goes deeper, so this bounds the stack too.
const TRIES: Range<usize> = 0..1_000;

/// Gives more of the vanished functions a new one, as long as others that have one can make room for them
/// by going elsewhere. In a group that is not too large there is no way to give more of them one.
///
/// `fits` names those that hold all a vanished function asserts, the best first. What is `fixed` stays.
#[requires(old.len() == fits.len())]
#[requires(fits.iter().zip(old).all(|(places, old)| places.iter().all(|place| new[*place].contain(old))))]
#[requires(claims.iter().all(|(old, place)| fixed.contains(old) || fits[*old].contains(place)))]
#[ensures(ret.len() >= old(claims.len()))]
#[ensures(fixed.iter().all(|index| ret.contains_key(index)))]
#[ensures(ret.iter().all(|(old, place)| fixed.contains(old) || fits[*old].contains(place)))]
#[ensures(holds_what_it_stands_for(&ret, old, new))]
#[ensures(nobody_finds_room(&ret, old, new, fits))]
pub(crate) fn extended(
    claims: Claims,
    fixed: &BTreeSet<usize>,
    (old, new): (&[Multiset<&str>], &[Multiset<&str>]),
    fits: &[Vec<usize>],
) -> Claims {
    let mut joins = Joins {
        old,
        fits,
        fixed,
        free: new.to_vec(),
        held_by: vec![BTreeSet::new(); new.len()],
        claims: Claims::new(),
    };
    for (index, place) in claims {
        joins.claim(index, place);
    }
    for group in groups(fits) {
        joins.take_what_is_free(&group);
        let mut tries = TRIES;
        while joins.gains_one(&group, &mut tries) {}
    }
    joins.claims
}

/// What nobody has claimed of each new function, if each holds the assertions of all it stands for together.
fn unclaimed<'s>(
    claims: &Claims,
    old: &[Multiset<&'s str>],
    new: &[Multiset<&'s str>],
) -> Option<Vec<Multiset<&'s str>>> {
    let mut free = new.to_vec();
    let all_have_room = claims.iter().all(|(index, place)| {
        let has_room = free[*place].contain(&old[*index]);
        free[*place].take_out(&old[*index]);
        has_room
    });
    all_have_room.then_some(free)
}

pub(super) fn holds_what_it_stands_for(
    claims: &Claims,
    old: &[Multiset<&str>],
    new: &[Multiset<&str>],
) -> bool {
    unclaimed(claims, old, new).is_some()
}

/// Whether none of those without a claim finds all it asserts unclaimed at a place that fits.
pub(super) fn nobody_finds_room(
    claims: &Claims,
    old: &[Multiset<&str>],
    new: &[Multiset<&str>],
    fits: &[Vec<usize>],
) -> bool {
    let free = unclaimed(claims, old, new).unwrap_or_default();
    let mut without = (0..old.len()).filter(|index| !claims.contains_key(index));
    without.all(|index| {
        !fits[index]
            .iter()
            .any(|place| free[*place].contain(&old[index]))
    })
}

/// The vanished functions, those together that can want the same new one, be it through others. One that
/// fits nowhere is in none.
#[ensures(no_place_is_wanted_twice(&ret, fits))]
#[ensures(ret.iter().map(Vec::len).sum::<usize>() == fits.iter().filter(|places| !places.is_empty()).count())]
fn groups(fits: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut wanted_by: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, places) in fits.iter().enumerate() {
        for place in places {
            wanted_by.entry(*place).or_default().push(index);
        }
    }
    let mut groups = Vec::new();
    let mut left: BTreeSet<usize> = wanted_by.values().flatten().copied().collect();
    while let Some(first) = left.pop_first() {
        let mut group = Vec::new();
        let mut open = vec![first];
        while let Some(index) = open.pop() {
            group.push(index);
            let wanted = fits[index]
                .iter()
                .filter_map(|place| wanted_by.remove(place));
            open.extend(wanted.flatten().filter(|other| left.remove(other)));
        }
        groups.push(group);
    }
    groups
}

/// Whether no two of the groups have a place in common that fits someone in each.
pub(super) fn no_place_is_wanted_twice(groups: &[Vec<usize>], fits: &[Vec<usize>]) -> bool {
    let wanted = groups.iter().map(|group| {
        let places = group.iter().flat_map(|index| &fits[*index]);
        places.collect::<BTreeSet<_>>()
    });
    let wanted: Vec<_> = wanted.collect();
    let all: BTreeSet<_> = wanted.iter().flatten().collect();
    all.len() == wanted.iter().map(BTreeSet::len).sum::<usize>()
}

/// Where a search stands.
#[derive(Clone)]
struct Open {
    /// Who needs a claim, the next one last.
    left: Vec<usize>,
    /// How many of them may go without.
    may_go: usize,
    /// Who got a claim on the way here, and keeps it.
    settled: BTreeSet<usize>,
}

/// A claim that was made, with those that had to go for it.
struct Move {
    index: usize,
    place: usize,
    gone: Vec<usize>,
}

struct Joins<'s> {
    old: &'s [Multiset<&'s str>],
    fits: &'s [Vec<usize>],
    /// Whoever keeps its claim in any case.
    fixed: &'s BTreeSet<usize>,
    /// What nobody has claimed of each new function.
    free: Vec<Multiset<&'s str>>,
    /// The old ones that each new function stands for.
    held_by: Vec<BTreeSet<usize>>,
    claims: Claims,
}

impl Joins<'_> {
    /// Those of the group without a claim.
    fn left(&self, group: &[usize]) -> Vec<usize> {
        let group = group.iter().copied();
        group
            .filter(|index| !self.claims.contains_key(index))
            .collect()
    }

    /// Gives each that finds all it asserts unclaimed the first place where it does.
    #[ensures(self.left(group).iter().all(|index| self.free_place(*index).is_none()))]
    fn take_what_is_free(&mut self, group: &[usize]) {
        for index in self.left(group) {
            if let Some(place) = self.free_place(index) {
                self.claim(index, place);
            }
        }
    }

    fn free_place(&self, index: usize) -> Option<usize> {
        let mut places = self.fits[index].iter().copied();
        places.find(|place| self.free[*place].contain(&self.old[index]))
    }

    /// Looks for a way in which at least one more of the group has a claim, and takes it.
    #[ensures(ret -> self.claims.len() > old(self.claims.len()))]
    #[ensures(!ret -> self.claims.len() == old(self.claims.len()))]
    fn gains_one(&mut self, group: &[usize], tries: &mut Range<usize>) -> bool {
        let left = self.left(group);
        let may_go = left.len().checked_sub(1);
        let open = may_go.map(|may_go| Open {
            left,
            may_go,
            settled: BTreeSet::new(),
        });
        open.and_then(|open| self.settles(open, tries)).is_some()
    }

    /// Gives all at the `left` a claim but for as many as may go without. If there is no such way, nothing
    /// has changed.
    fn settles(&mut self, mut open: Open, tries: &mut Range<usize>) -> Option<()> {
        let Some(index) = open.left.pop() else {
            return Some(());
        };
        let places = self.fits[index].iter().copied().map(Some);
        let mut ways = places.chain(once(None));
        ways.find_map(|place| {
            tries.next()?;
            match place {
                Some(place) => self.settles_at(index, place, &open, tries),
                None => self.settles_without(&open, tries),
            }
        })
    }

    /// The same where this one has a claim to this place, and keeps it whoever else gets one.
    #[ensures(ret.is_some() -> self.claims.get(&index) == Some(&place))]
    #[ensures(ret.is_none() -> self.claims.len() == old(self.claims.len()))]
    fn settles_at(
        &mut self,
        index: usize,
        place: usize,
        open: &Open,
        tries: &mut Range<usize>,
    ) -> Option<()> {
        let made = self.make_room(index, place, &open.settled)?;
        let mut then = open.clone();
        then.left.extend(&made.gone);
        then.settled.insert(index);
        let settled = self.settles(then, tries);
        if settled.is_none() {
            self.take_back(&made);
        }
        settled
    }

    /// The same where this one goes without.
    fn settles_without(&mut self, open: &Open, tries: &mut Range<usize>) -> Option<()> {
        let mut then = open.clone();
        then.may_go = open.may_go.checked_sub(1)?;
        self.settles(then, tries)
    }

    /// Claims the place. Whoever holds something there that is missing has to go, unless it is settled.
    #[requires(!self.claims.contains_key(&index))]
    #[ensures(ret.is_some() -> self.claims.get(&index) == Some(&place))]
    #[ensures(ret.as_ref().is_none_or(|made| !made.gone.iter().any(|index| self.claims.contains_key(index) || settled.contains(index))))]
    #[ensures(ret.is_none() -> self.claims.len() == old(self.claims.len()))]
    fn make_room(&mut self, index: usize, place: usize, settled: &BTreeSet<usize>) -> Option<Move> {
        let mut missing = self.old[index].clone();
        missing.take_out(&self.free[place]);
        let holders = self.held_by[place].iter().copied();
        let holders = holders.filter(|index| {
            let may_go = !self.fixed.contains(index) && !settled.contains(index);
            may_go && missing.meets(&self.old[*index])
        });
        let gone: Vec<_> = holders.collect();
        for index in &gone {
            self.give_up(*index, place);
        }
        let made = Move { index, place, gone };
        if self.free[place].contain(&self.old[index]) {
            self.claim(index, place);
            Some(made)
        } else {
            self.bring_back(&made);
            None
        }
    }

    #[ensures(!self.claims.contains_key(&made.index))]
    #[ensures(made.gone.iter().all(|index| self.claims.get(index) == Some(&made.place)))]
    fn take_back(&mut self, made: &Move) {
        self.give_up(made.index, made.place);
        self.bring_back(made);
    }

    fn bring_back(&mut self, made: &Move) {
        for index in &made.gone {
            self.claim(*index, made.place);
        }
    }

    #[requires(self.free[place].contain(&self.old[index]))]
    #[ensures(self.claims.get(&index) == Some(&place) && self.held_by[place].contains(&index))]
    #[ensures(self.free[place].len() + self.old[index].len() == old(self.free[place].len()))]
    fn claim(&mut self, index: usize, place: usize) {
        self.free[place].take_out(&self.old[index]);
        self.held_by[place].insert(index);
        self.claims.insert(index, place);
    }

    #[requires(self.claims.get(&index) == Some(&place))]
    #[ensures(!self.claims.contains_key(&index) && !self.held_by[place].contains(&index))]
    #[ensures(self.free[place].contain(&self.old[index]))]
    fn give_up(&mut self, index: usize, place: usize) {
        self.claims.remove(&index);
        self.held_by[place].remove(&index);
        self.free[place].add(&self.old[index]);
    }
}
