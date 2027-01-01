//! How a piece of code can end, as far as that is certain without running it. Every reader asks this in
//! the same way, so it stands here once: whether a condition holds, which branch is taken, and whether
//! anything behind is reached.

use contracts::{ensures, requires};

use super::function::Ignored;

/// The ways in which a condition, a command or a block can end. What the run decides can end in more than
/// one, and what never ends has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ways(u8);

impl Ways {
    /// Nothing runs behind it. A `continue` has none either, since no later round is unlike the first.
    pub(crate) const NONE: Self = Self(0);
    /// It holds, or succeeded, and the code goes on behind it.
    pub(crate) const HOLDS: Self = Self(1);
    /// It does not hold, or failed, and the code goes on behind it.
    pub(crate) const FAILS: Self = Self(1 << 1);
    /// The code goes on behind the loop around it.
    pub(crate) const BREAKS: Self = Self(1 << 2);
    /// The function or the script is over, as after a `return`.
    pub(crate) const LEAVES: Self = Self(1 << 3);
    /// It leaves more loops than the one around it, as a `break 2` does in shell.
    pub(crate) const BREAKS_OUT: Self = Self(1 << 4);
    /// Only the run decides whether it holds.
    pub(crate) const ANY: Self = Self(Self::HOLDS.0 | Self::FAILS.0);

    pub(crate) fn holds(self) -> bool {
        self.has(Self::HOLDS)
    }

    pub(crate) fn fails(self) -> bool {
        self.has(Self::FAILS)
    }

    pub(crate) fn breaks(self) -> bool {
        self.has(Self::BREAKS)
    }

    pub(crate) fn leaves(self) -> bool {
        self.has(Self::LEAVES)
    }

    /// Whether anything behind it is ever reached.
    pub(crate) fn passes(self) -> bool {
        self.has(Self::ANY)
    }

    /// Whether any of these ways is among them.
    fn has(self, ways: Self) -> bool {
        self.0 & ways.0 != 0
    }

    /// Only the others.
    #[ensures(!ret.has(ways) && ret.or_those_of(ways) == self.or_those_of(ways))]
    pub(crate) fn without(self, ways: Self) -> Self {
        Self(self.0 & !ways.0)
    }

    /// Whether it holds, where that is the same in every run that goes on behind it.
    #[ensures(ret == Some(true) -> self.holds() && !self.fails())]
    #[ensures(ret == Some(false) -> self.fails() && !self.holds())]
    #[ensures(ret.is_none() -> self.holds() == self.fails())]
    pub(crate) fn truth(self) -> Option<bool> {
        (self.holds() != self.fails()).then_some(self.holds())
    }

    /// How far something is left out that runs behind it only where it `wanted` to hold, or to fail. A run
    /// that does not go on behind it ended in a way of its own, so it does not count.
    #[ensures((ret == Ignored::Always) == (!self.passes() || self.truth() == Some(!wanted)))]
    #[ensures((ret == Ignored::Never) == (self.truth() == Some(wanted)))]
    pub(crate) fn leaves_out(self, wanted: bool) -> Ignored {
        let (reaches, misses) = if wanted {
            (self.holds(), self.fails())
        } else {
            (self.fails(), self.holds())
        };
        match (reaches, misses) {
            (false, _) => Ignored::Always,
            (true, true) => Ignored::Sometimes,
            (true, false) => Ignored::Never,
        }
    }

    #[ensures(ret.truth() == self.truth().map(|holds| !holds))]
    #[ensures(ret.passes() == self.passes() && ret.ends_elsewhere() == self.ends_elsewhere())]
    pub(crate) fn opposite(self) -> Self {
        self.choice(Self::FAILS, Self::HOLDS)
    }

    /// The ways of both, where one of the two runs.
    #[ensures(ret.truth().is_some() -> [self, other].iter().all(|one| !one.passes() || one.truth() == ret.truth()))]
    #[ensures(ret.passes() == (self.passes() || other.passes()))]
    #[ensures([Self::BREAKS, Self::BREAKS_OUT, Self::LEAVES].iter().all(|way| ret.has(*way) == (self.has(*way) || other.has(*way))))]
    pub(crate) fn or_those_of(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Those in which the code does not go on behind it.
    #[ensures(!ret.passes() && ret.or_those_of(Self::ANY) == self.or_those_of(Self::ANY))]
    pub(crate) fn ends_elsewhere(self) -> Self {
        self.without(Self::ANY)
    }

    /// `if self { then } else { other }`
    #[ensures(!self.passes() -> ret == self)]
    #[ensures(self.truth() == Some(true) -> ret == self.ends_elsewhere().or_those_of(then))]
    #[ensures(self.truth() == Some(false) -> ret == self.ends_elsewhere().or_those_of(other))]
    #[ensures(self.holds() && self.fails() -> ret == self.ends_elsewhere().or_those_of(then).or_those_of(other))]
    pub(crate) fn choice(self, then: Self, other: Self) -> Self {
        let taken = then.only_if(self.holds());
        let taken = taken.or_those_of(other.only_if(self.fails()));
        self.ends_elsewhere().or_those_of(taken)
    }

    /// These if it `is_taken`, and else none.
    #[ensures(ret == if is_taken { self } else { Self::NONE })]
    fn only_if(self, is_taken: bool) -> Self {
        Self(self.0 * u8::from(is_taken))
    }

    /// `self && next`
    #[ensures(ret.holds() == (self.holds() && next.holds()))]
    #[ensures(ret.fails() == (self.fails() || self.holds() && next.fails()))]
    #[ensures(ret.leaves() == (self.leaves() || self.holds() && next.leaves()))]
    pub(crate) fn and(self, next: Self) -> Self {
        self.choice(next, Self::FAILS)
    }

    /// `self || next`
    #[ensures(ret.fails() == (self.fails() && next.fails()))]
    #[ensures(ret.holds() == (self.holds() || self.fails() && next.holds()))]
    #[ensures(ret.leaves() == (self.leaves() || self.fails() && next.leaves()))]
    pub(crate) fn or(self, next: Self) -> Self {
        self.choice(Self::HOLDS, next)
    }

    /// `self; next`
    #[ensures(ret.passes() == (self.passes() && next.passes()))]
    #[ensures(ret.leaves() == (self.leaves() || self.passes() && next.leaves()))]
    #[ensures(self.passes() -> ret.truth() == next.truth())]
    pub(crate) fn then(self, next: Self) -> Self {
        self.choice(next, next)
    }

    /// `while self { body } else { at_its_end }`, where a `break` leaves out the last block. One that leaves
    /// more loops than this may end the next one or those around it.
    #[ensures(ret.passes() == (self.fails() && at_its_end.passes() || self.holds() && body.breaks()))]
    #[ensures(ret.leaves() == (self.leaves() || self.holds() && body.leaves() || self.fails() && at_its_end.leaves()))]
    #[ensures(ret.breaks() == (self.breaks() || self.fails() && at_its_end.breaks() || self.holds() && body.has(Self::BREAKS_OUT)))]
    pub(crate) fn repeats(self, body: Self, at_its_end: Self) -> Self {
        let further_out = Self::BREAKS.or_those_of(Self::BREAKS_OUT);
        let broken = Self::ANY.only_if(body.breaks());
        let broken = broken.or_those_of(further_out.only_if(body.has(Self::BREAKS_OUT)));
        let round = body
            .ends_elsewhere()
            .without(further_out)
            .or_those_of(broken);
        self.choice(round, at_its_end)
    }
}

/// How far a branch of an `if` is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Branch {
    /// Its condition, which is asked where none before it held.
    pub(crate) condition: Ignored,
    pub(crate) body: Ignored,
}

/// How far each branch of an `if` is left out. An `else` is one whose condition always holds.
#[ensures(ret.len() == conditions.len())]
#[ensures(ret.iter().all(|branch| branch.condition <= branch.body))]
#[ensures(ret.iter().filter(|branch| branch.body == Ignored::Never).count() <= 1)]
#[ensures(ret.iter().zip(conditions).all(|(branch, ways)| ways.holds() || branch.body == Ignored::Always))]
pub(crate) fn branches(conditions: &[Ways]) -> Vec<Branch> {
    let mut before = Ways::FAILS;
    let branches = conditions.iter().map(|condition| {
        let branch = Branch {
            condition: before.leaves_out(false),
            body: before.opposite().and(*condition).leaves_out(true),
        };
        before = before.or(*condition);
        branch
    });
    branches.collect()
}

/// How an `if` ends whose branches end like this, and that ends as `otherwise` where it takes none.
#[requires(conditions.len() == bodies.len())]
#[ensures(ret.passes() -> otherwise.passes() || bodies.iter().zip(conditions).any(|(body, condition)| condition.holds() && body.passes()))]
#[ensures(!ret.passes() -> !otherwise.passes() || conditions.iter().any(|condition| !condition.fails()))]
pub(crate) fn of_branches(conditions: &[Ways], bodies: &[Ways], otherwise: Ways) -> Ways {
    let branches = conditions.iter().zip(bodies);
    branches.rev().fold(otherwise, |others, (condition, body)| {
        condition.choice(*body, others)
    })
}

impl From<bool> for Ways {
    fn from(holds: bool) -> Self {
        if holds { Self::HOLDS } else { Self::FAILS }
    }
}
