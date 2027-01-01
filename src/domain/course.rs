//! The course of a run through a source, as a reader follows it from the first place to the last. What a
//! language has for ending a block its reader knows; what follows from it is the same for all.

use std::mem::replace;

use contracts::ensures;

use super::choice::Ways;
use super::reach::Reach;

/// How far a reader has followed the code.
#[derive(Debug)]
pub(crate) struct Course<P: Ord> {
    pub(crate) reach: Reach<P>,
    /// How what ran so far in the block or the expression at hand can have ended.
    now: Ways,
}

impl<P: Ord + Copy> Course<P> {
    pub(crate) fn new() -> Self {
        Self {
            reach: Reach::new(),
            now: Ways::HOLDS,
        }
    }
}

/// A reader that goes through the code in the order in which it runs.
pub(crate) trait Follow<P: Ord + Copy>: Sized {
    fn course(&mut self) -> &mut Course<P>;

    /// Goes on in a stretch that is reached, or not, if that is another than the one around. `range` is
    /// where it begins and what stands behind it.
    #[ensures(self.course().reach.is_reached() == old(self.course().reach.is_reached()))]
    fn stretch<T>(
        &mut self,
        is_reached: bool,
        range: impl FnOnce() -> (P, P),
        go_on: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if is_reached == self.course().reach.is_reached() {
            return go_on(self);
        }
        let (from, behind) = range();
        self.course().reach.enter(from, is_reached);
        let result = go_on(self);
        self.course().reach.leave(behind);
        result
    }

    /// Goes on where the code gets only if `is_reached`, and only if it got here.
    fn only_if<T>(
        &mut self,
        is_reached: bool,
        range: impl FnOnce() -> (P, P),
        go_on: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let got_here = self.course().reach.is_reached();
        self.stretch(is_reached && got_here, range, go_on)
    }

    /// How something ends by itself, whatever ran before it.
    #[ensures(self.course().now == old(self.course().now))]
    fn alone(&mut self, run: impl FnOnce(&mut Self)) -> Ways {
        let before = replace(&mut self.course().now, Ways::HOLDS);
        run(self);
        replace(&mut self.course().now, before)
    }

    /// Something that runs behind what ran so far.
    #[ensures(!old(self.course().now).passes() -> self.course().now == old(self.course().now))]
    #[ensures(self.course().reach.is_reached() == old(self.course().reach.is_reached()))]
    fn next(&mut self, range: impl FnOnce() -> (P, P), run: impl FnOnce(&mut Self) -> Ways) {
        let before = self.course().now;
        let own = self.only_if(before.passes(), range, run);
        self.course().now = before.then(own);
    }
}
