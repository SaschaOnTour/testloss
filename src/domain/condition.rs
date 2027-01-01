//! Conditions of a build, kept as they are written until all that concern one thing are together. Only
//! then can be said whether it is there in every build, in some or in none: `unix` and `not(unix)` both
//! hold sometimes, and never together.

use std::collections::BTreeSet;

use contracts::ensures;

use super::choice::Ways;
use super::function::{Ignored, Often};

/// How many of the names in a condition are tried with both values. What is still open then, among more
/// builds than that, is called open.
const TRIED: usize = 12;

/// The name that is set when the tests are built, and that of debug assertions.
pub(crate) const TEST: &str = "test";
pub(crate) const DEBUG_ASSERTIONS: &str = "debug_assertions";

/// When something is built.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Condition {
    Is(bool),
    /// It depends on what is built, for which machine and how: `test`, `unix`, `feature = "x"`
    OfTheBuild(String),
    Not(Box<Self>),
    All(Vec<Self>),
    Any(Vec<Self>),
}

impl Default for Condition {
    fn default() -> Self {
        Self::ALWAYS
    }
}

/// Names and the values they are given.
type Known<'c> = Vec<(&'c str, bool)>;

impl Condition {
    pub(crate) const ALWAYS: Self = Self::All(Vec::new());

    pub(crate) fn named(name: &str) -> Self {
        Self::OfTheBuild(name.to_owned())
    }

    pub(crate) fn opposite(self) -> Self {
        Self::Not(Box::new(self))
    }

    pub(crate) fn and(self, other: Self) -> Self {
        self.and_all([other])
    }

    pub(crate) fn or(self, other: Self) -> Self {
        Self::Any(vec![self, other])
    }

    /// This one and the others. They stand beside each other, so that it does not grow with each step further
    /// in, most of which ask for nothing.
    pub(crate) fn and_all(&self, others: impl IntoIterator<Item = Self>) -> Self {
        let mut all = match self {
            Self::All(parts) => parts.clone(),
            one => vec![one.clone()],
        };
        all.extend(others);
        Self::All(all)
    }

    /// Whether it holds, if that is the same in every build.
    #[ensures(ret.is_none_or(|truth| [true, false].iter().all(|set| self.holds_if(&|_| *set) == truth)))]
    pub(crate) fn truth(&self) -> Option<bool> {
        self.truth_if(Vec::new())
    }

    /// The same for those builds in which tests run.
    #[ensures(ret.is_none_or(|truth| [true, false].iter().all(|set| self.holds_if(&|name| *set || name == TEST) == truth)))]
    #[ensures(self.names().is_empty() -> ret.is_some())]
    pub(crate) fn truth_in_tests(&self) -> Option<bool> {
        self.truth_if(vec![(TEST, true)])
    }

    /// Whether the other one is certain to hold in every build in which this one does. Tests are taken to be built with
    /// debug assertions, as they are unless somebody asks for something else.
    #[ensures(self == other -> ret)]
    #[ensures(ret -> [true, false].iter().all(|set| !self.holds_if(&|_| *set) || other.holds_if(&|_| *set)))]
    pub(crate) fn implies(&self, other: &Self) -> bool {
        let unusual = Self::named(TEST).and(Self::named(DEBUG_ASSERTIONS).opposite());
        let holds_too = self.clone().opposite().or(other.clone());
        holds_too.or(unusual).truth() == Some(true)
    }

    /// How far a test is left out that is there only where this holds.
    #[ensures((ret == Ignored::Never) == (self.truth_in_tests() == Some(true)))]
    #[ensures((ret == Ignored::Always) == (self.truth_in_tests() == Some(false)))]
    pub(crate) fn leaves_out(&self) -> Ignored {
        self.truth_in_tests()
            .map_or(Ways::ANY, Ways::from)
            .leaves_out(true)
    }

    /// In how many of the `runs` of a test this holds. One without any is looked at as if it had them all.
    #[ensures(self.truth_in_tests() == Some(true) -> ret == Often::Always)]
    #[ensures(self.truth_in_tests() == Some(false) -> ret == Often::Never)]
    pub(crate) fn how_often_in(&self, runs: &Self) -> Often {
        let has_none = Self::Is(runs.truth_in_tests() == Some(false));
        let runs = runs.clone().or(has_none);
        let in_each = runs.clone().opposite().or(self.clone());
        let in_any = runs.and(self.clone());
        often(in_each.truth_in_tests(), in_any.truth_in_tests())
    }

    /// Whether it holds in the build in which those names are set.
    pub(super) fn holds_if(&self, is_set: &dyn Fn(&str) -> bool) -> bool {
        let mut parts = self.parts().iter().map(|part| part.holds_if(is_set));
        match self {
            Self::Is(holds) => *holds,
            Self::OfTheBuild(name) => is_set(name),
            Self::Not(_) => !parts.all(|holds| holds),
            Self::All(_) => parts.all(|holds| holds),
            Self::Any(_) => parts.any(|holds| holds),
        }
    }

    fn truth_if<'c>(&'c self, mut known: Known<'c>) -> Option<bool> {
        let names: BTreeSet<_> = self.names().into_iter().collect();
        let open = names
            .into_iter()
            .filter(|name| !known.iter().any(|(known, _)| known == name));
        let tried: Vec<_> = open.take(TRIED).collect();
        self.truth_with(&mut known, &tried)
    }

    fn names(&self) -> Vec<&str> {
        match self {
            Self::OfTheBuild(name) => vec![name],
            other => other.parts().iter().flat_map(Self::names).collect(),
        }
    }

    /// Whether it holds with what is known, if that is the same for every value of the `open` names.
    fn truth_with<'c>(&self, known: &mut Known<'c>, open: &[&'c str]) -> Option<bool> {
        let truth = self.ways(known).truth();
        let Some((name, others)) = open.split_first().filter(|_| truth.is_none()) else {
            return truth;
        };
        let mut truth_if = |value| {
            known.push((name, value));
            let truth = self.truth_with(known, others);
            known.pop();
            truth
        };
        let first = truth_if(true)?;
        truth_if(false).filter(|second| *second == first)
    }

    fn ways(&self, known: &Known) -> Ways {
        let parts = self.parts().iter().map(|part| part.ways(known));
        match self {
            Self::Is(holds) => Ways::from(*holds),
            Self::OfTheBuild(name) => {
                let value = known.iter().find(|(known, _)| known == name);
                value.map_or(Ways::ANY, |(_, holds)| Ways::from(*holds))
            }
            Self::Not(_) => parts.fold(Ways::HOLDS, Ways::and).opposite(),
            Self::All(_) => parts.fold(Ways::HOLDS, Ways::and),
            Self::Any(_) => parts.fold(Ways::FAILS, Ways::or),
        }
    }

    fn parts(&self) -> &[Self] {
        match self {
            Self::Is(_) | Self::OfTheBuild(_) => &[],
            Self::Not(part) => std::slice::from_ref(part),
            Self::All(parts) | Self::Any(parts) => parts,
        }
    }
}

/// How often something holds, by whether it does in each run and in any of them, as far as that is certain.
#[ensures((ret == Often::Always) == (in_each == Some(true)))]
#[ensures((ret == Often::Never) == (in_any == Some(false) && in_each != Some(true)))]
fn often(in_each: Option<bool>, in_any: Option<bool>) -> Often {
    match (in_each, in_any) {
        (Some(true), _) => Often::Always,
        (_, Some(false)) => Often::Never,
        _ => Often::Sometimes,
    }
}
