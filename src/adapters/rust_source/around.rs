//! What a place in a Rust file stands in.

use crate::domain::condition::Condition;
use crate::domain::contract::Clause;

/// What an `impl` or a `trait` means for the functions in it.
#[derive(Clone, Copy)]
pub(super) struct Block<'c> {
    /// What it is for, as it is written.
    pub(super) owner: &'c str,
    /// What it holds each of its methods to.
    pub(super) invariants: &'c [Clause],
}

impl Block<'_> {
    const NONE: Self = Self {
        owner: "",
        invariants: &[],
    };

    /// Only functions with a `self` are held to anything.
    pub(super) fn at_function(self, takes_self: bool) -> Self {
        let invariants = if takes_self { self.invariants } else { &[] };
        Self { invariants, ..self }
    }
}

/// What the tokens at hand stand in.
#[derive(Clone, Copy)]
pub(super) struct Around<'c> {
    /// The innermost function, as an index into the found ones.
    pub(super) function: Option<usize>,
    /// In `proptest!` and in no function there, so that a function is a test.
    pub(super) in_proptest: bool,
    /// In the arguments of an assertion macro, where a list is a value and no table of cases.
    pub(super) in_assertion: bool,
    /// In what is not built, or in an assertion about constants.
    pub(super) is_unreached: bool,
    /// When they are built, by all conditions in the file that are for them.
    pub(super) built: &'c Condition,
    /// The innermost `impl` or `trait`.
    pub(super) block: Block<'c>,
}

impl<'c> Around<'c> {
    pub(super) const NOTHING: Self = Self {
        function: None,
        in_proptest: false,
        in_assertion: false,
        is_unreached: false,
        built: &Condition::ALWAYS,
        block: Block::NONE,
    };

    /// What stands there where only this is `built`. An assertion that never is is never reached.
    pub(super) fn only_where(self, built: &'c Condition) -> Self {
        Self {
            is_unreached: self.is_unreached || built.truth_in_tests() == Some(false),
            built,
            ..self
        }
    }

    /// The body of a function that stands there. What a test holds that is never built stays what it is, as
    /// under a mark.
    pub(super) fn in_function(self, index: usize) -> Self {
        let is_never = self.built.truth_in_tests() == Some(false);
        Self {
            function: Some(index),
            built: if is_never {
                Self::NOTHING.built
            } else {
                self.built
            },
            ..Self::NOTHING
        }
    }
}
