//! What a place in a Rust file stands in.

use super::condition::Built;
use crate::domain::contract::Clause;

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
    pub(super) built: &'c Built,
    /// What the `impl` around holds each of its methods to.
    pub(super) invariants: &'c [Clause],
}

impl<'c> Around<'c> {
    pub(super) const NOTHING: Self = Self {
        function: None,
        in_proptest: false,
        in_assertion: false,
        is_unreached: false,
        built: &Built::ALWAYS,
        invariants: &[],
    };

    /// What stands there where only this is `built`. An assertion that never is is never reached.
    pub(super) fn only_where(self, built: &'c Built) -> Self {
        Self {
            is_unreached: self.is_unreached || built.truth() == Some(false),
            built,
            ..self
        }
    }

    /// A function that stands there. What an `impl` holds its methods to is only for those with a `self`.
    pub(super) fn at_function(self, takes_self: bool) -> Self {
        let invariants = if takes_self { self.invariants } else { &[] };
        Self { invariants, ..self }
    }

    /// The body of a function that stands there. What a test holds that is never built stays what it is, as
    /// under a mark.
    pub(super) fn in_function(self, index: usize) -> Self {
        let is_never = self.built.truth() == Some(false);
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
