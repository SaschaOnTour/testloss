//! A function as the comparison sees it.

use std::collections::BTreeSet;

use contracts::ensures;

use super::condition::Condition;
use super::contract::Clause;

/// Where a function's name stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    pub(crate) file: String,
    pub(crate) line: usize,
}

/// When a test is left out of a normal run. The order is the comparison: more is worse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Ignored {
    #[default]
    Never,
    /// Under a condition, so only in some builds or runs.
    Sometimes,
    Always,
}

/// In how many runs of a test something holds. The order is the comparison: less is worse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Often {
    #[default]
    Never,
    Sometimes,
    Always,
}

/// What an assertion holds the code to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Says {
    /// `assert!`
    ThatAConditionHolds,
    /// `assert_eq!`
    WhatAValueIs,
    /// A call of an asserting function: what it says stands there.
    WhatAHelperChecks,
}

/// One use of an assertion macro, or one call of an asserting function.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Assertion {
    /// The name and the arguments, without what formatting and comments change.
    pub(crate) text: String,
    pub(crate) says: Says,
}

/// The rows of an array, without what formatting and comments change.
pub(crate) type Table = Vec<String>;

/// A function of one of the two trees.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Function {
    pub(crate) name: String,
    pub(crate) place: Place,
    /// What it stands in, outermost first: inline modules, classes, and what an `impl` or `trait` is for.
    pub(crate) modules: Vec<String>,
    /// What an `impl` is for, as it is written. The last of the `modules` is only the name of it, which stays
    /// the same when the type gets another parameter or moves.
    pub(crate) owner: String,
    /// By its attribute, by standing in `proptest!`, by its name, or as the call of a helper that
    /// the configuration names.
    pub(crate) is_test: bool,
    /// Whether the test harness runs it by itself.
    pub(crate) has_test_attribute: bool,
    pub(crate) ignored: Ignored,
    /// Whether something other than a mark leaves it out.
    pub(crate) left_out: LeftOut,
    pub(crate) called: Called,
    pub(crate) should_panic: Often,
    pub(crate) assertions: Vec<Assertion>,
    /// What `#[requires]`, `#[ensures]` and `#[invariant]` ask for. These are not among the assertions.
    pub(crate) contract: Vec<Clause>,
    /// The builds in which it is there.
    pub(crate) built: Condition,
    /// How many assertions stand there that are never reached or compare constants. They check
    /// nothing, and are not among the others.
    pub(crate) idle: usize,
    /// The arrays in the body that stand in no assertion.
    pub(crate) tables: Vec<Table>,
    /// How many `#[case]` attributes it has.
    pub(crate) cases: usize,
    /// The names it calls.
    pub(crate) calls: BTreeSet<String>,
    /// The body, without what formatting and comments change.
    pub(crate) body: String,
    /// The helper and its arguments, if this is such a call; for a function there are none.
    pub(crate) words: Vec<String>,
}

impl Function {
    /// Whether it is one of the functions that are compared: a test, or one that asserts or has a contract.
    pub(crate) fn is_check(&self) -> bool {
        self.is_test || !self.assertions.is_empty() || !self.contract.is_empty()
    }

    /// How many of its assertions say `what`.
    #[ensures((ret > 0) == self.assertions.iter().any(|one| one.says == what))]
    pub(crate) fn saying(&self, what: Says) -> usize {
        self.assertions.iter().filter(|a| a.says == what).count()
    }
}

/// Whether the file a function stands in runs it. One version alone does not say whether a test runs
/// that nobody calls, since a harness may find it. That a call is gone does (INV-12).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Called {
    /// Somebody else may run it, or always does.
    #[default]
    Unknown,
    Yes,
    /// Nothing that runs calls it, and how that comes.
    No(String),
}

/// Whether something is left out of a normal run by what stands elsewhere, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LeftOut {
    pub(crate) ignored: Ignored,
    pub(crate) because: String,
}

impl LeftOut {
    pub(crate) fn always(because: impl Into<String>) -> Self {
        Self {
            ignored: Ignored::Always,
            because: because.into(),
        }
    }

    /// The worse of the two, and this one if they are equal.
    #[ensures(ret.ignored == old(self.ignored).max(old(other.ignored)))]
    pub(crate) fn or_worse(self, other: Self) -> Self {
        if other.ignored > self.ignored {
            other
        } else {
            self
        }
    }
}
