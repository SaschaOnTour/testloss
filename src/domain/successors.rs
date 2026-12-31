//! Which new call of a helper may be what became of a vanished one.
//!
//! The arguments of such a call are its identity, so a call with another word in it is gone. Beside
//! the loss the report names the new call that shares an argument with it that no third call holds:
//! a label, or the command that is tried. The loss is reported all the same, since a case that was
//! dropped and one that was added can share a word too.

use std::collections::{BTreeMap, BTreeSet};

use contracts::ensures;

use super::finding::Named;
use super::function::Function;

/// The names of the calls that hold an argument.
type Holders<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

/// The new calls, and which argument stands in which call of either tree.
pub(crate) struct Successors<'a> {
    before: Holders<'a>,
    after: Holders<'a>,
    new: BTreeMap<&'a str, &'a Function>,
}

impl<'a> Successors<'a> {
    pub(crate) fn among(
        before: &'a [Function],
        after: &'a [Function],
        new: &[&'a Function],
    ) -> Self {
        Self {
            before: holders(before),
            after: holders(after),
            new: new.iter().map(|call| (call.name.as_str(), *call)).collect(),
        }
    }

    /// The new call that alone shares an argument with `gone`, which alone held it.
    #[ensures(ret.as_ref().is_none_or(|now| now.name != gone.name))]
    pub(crate) fn of(&self, gone: &Function) -> Option<Named> {
        let successor = arguments(gone).find_map(|argument| {
            only(self.before.get(argument))?;
            self.new.get(only(self.after.get(argument))?)
        });
        successor.map(|call| Named::from(*call))
    }
}

/// The words behind the helper's name.
fn arguments(call: &Function) -> impl Iterator<Item = &str> {
    call.words.iter().skip(1).map(String::as_str)
}

fn holders(functions: &[Function]) -> Holders<'_> {
    let mut holders = Holders::new();
    for call in functions {
        for argument in arguments(call) {
            holders.entry(argument).or_default().insert(&call.name);
        }
    }
    holders
}

/// The name, if it is the only one.
fn only<'a>(names: Option<&BTreeSet<&'a str>>) -> Option<&'a str> {
    names.filter(|names| names.len() == 1)?.first().copied()
}
