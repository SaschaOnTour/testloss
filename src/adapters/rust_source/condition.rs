//! Conditions of a build, kept as they are written until all that concern one thing are together. Only
//! then can be said whether it is there in every build, in some or in none: `unix` and `not(unix)` both
//! hold sometimes, and never together.

use std::collections::BTreeSet;
use std::iter::once;

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

use super::text::normalised;
use super::tokens::{group, is_punct};
use crate::domain::choice::Ways;
use crate::domain::function::Ignored;

/// How many of the names in a condition are tried with both values. What is still open then, among more
/// builds than that, is called open.
const TRIED: usize = 12;

/// When something is built.
#[derive(Clone, Debug)]
pub(super) enum Condition {
    Is(bool),
    /// It depends on the machine or on how the build is started: `unix`, `feature = "x"`
    OfTheBuild(String),
    Not(Box<Self>),
    All(Vec<Self>),
    Any(Vec<Self>),
}

/// Names and the values they are given.
type Known<'c> = Vec<(&'c str, bool)>;

impl Condition {
    /// The one that is written in a `cfg(…)`.
    pub(super) fn of(written: &[TokenTree]) -> Self {
        let name = written.first().map_or(String::new(), ToString::to_string);
        let parts = || parts(group(written.get(1), Delimiter::Parenthesis));
        match name.as_str() {
            "test" | "true" => Self::Is(true),
            "false" => Self::Is(false),
            "not" => Self::All(parts()).opposite(),
            "all" => Self::All(parts()),
            "any" => Self::Any(parts()),
            _ => Self::OfTheBuild(normalised(written.iter().cloned().collect())),
        }
    }

    /// The one in these brackets.
    pub(super) fn within(brackets: &Group) -> Self {
        Self::of(&brackets.stream().into_iter().collect::<Vec<_>>())
    }

    pub(super) fn opposite(self) -> Self {
        Self::Not(Box::new(self))
    }

    pub(super) fn and(self, other: Self) -> Self {
        Self::All(once(self).chain(once(other)).collect())
    }

    pub(super) fn or(self, other: Self) -> Self {
        Self::Any(once(self).chain(once(other)).collect())
    }

    /// Whether it holds, if that is the same in every build.
    pub(super) fn truth(&self) -> Option<bool> {
        let names: BTreeSet<_> = self.names().into_iter().collect();
        let tried: Vec<_> = names.into_iter().take(TRIED).collect();
        self.truth_with(&mut Vec::new(), &tried)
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

/// The conditions under which something is there. Each of them has to hold, so without any it always is.
#[derive(Clone, Debug)]
pub(super) struct Built(Vec<Condition>);

impl Built {
    pub(super) const ALWAYS: Self = Self(Vec::new());

    pub(super) fn and(&self, others: impl IntoIterator<Item = Condition>) -> Self {
        Self(self.0.iter().cloned().chain(others).collect())
    }

    /// How far a test is left out that is there only where this holds.
    pub(super) fn leaves_out(&self) -> Ignored {
        match self.truth() {
            Some(true) => Ignored::Never,
            Some(false) => Ignored::Always,
            None => Ignored::Sometimes,
        }
    }

    /// Whether it is there, if that is the same in every build.
    pub(super) fn truth(&self) -> Option<bool> {
        Condition::All(self.0.clone()).truth()
    }
}

/// The conditions between the commas.
fn parts(list: Option<&Group>) -> Vec<Condition> {
    let list = list.map_or(TokenStream::new(), Group::stream);
    let list: Vec<_> = list.into_iter().collect();
    let parts = list.split(|token| is_punct(token, ','));
    let parts = parts.filter(|part| !part.is_empty());
    parts.map(Condition::of).collect()
}

/// The branches of a `cfg_if!`, each with when it is built, if that is what the tokens are.
pub(super) fn arms(tokens: &[TokenTree]) -> Option<Vec<(Condition, &Group)>> {
    let mut arms = Vec::new();
    let mut before = Vec::new();
    let mut rest = tokens;
    loop {
        let (own, block, behind) = arm(rest)?;
        let none_before = Condition::Any(before.clone()).opposite();
        arms.push((none_before.and(own.clone()), block));
        before.push(own);
        rest = match behind {
            [] => return Some(arms),
            [TokenTree::Ident(word), others @ ..] if word == "else" => others,
            _ => return None,
        };
    }
}

/// `if #[cfg(…)] { … }` or only a block, and what follows.
fn arm(tokens: &[TokenTree]) -> Option<(Condition, &Group, &[TokenTree])> {
    let (condition, from_block) = match tokens {
        [
            TokenTree::Ident(word),
            sign,
            TokenTree::Group(attribute),
            others @ ..,
        ] if word == "if" && is_punct(sign, '#') => {
            let attribute: Vec<_> = attribute.stream().into_iter().collect();
            let condition = group(attribute.get(1), Delimiter::Parenthesis)?;
            (Condition::within(condition), others)
        }
        block => (Condition::Is(true), block),
    };
    let (block, behind) = from_block.split_first()?;
    let block = group(Some(block), Delimiter::Brace)?;
    Some((condition, block, behind))
}
