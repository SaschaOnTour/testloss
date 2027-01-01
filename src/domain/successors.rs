//! Which new call of a helper is what became of a vanished one.
//!
//! The arguments of such a call are its identity, so a call with another word in it is another one. But
//! mostly it is the old one, edited. It is taken for that if it shares an argument with the old one that
//! no third call holds, such as a label or the command that is tried, or if most of its words are the same.
//! The edit is reported all the same: it can be the expected result that turned around.

use std::collections::{BTreeMap, BTreeSet};

use contracts::ensures;

use super::function::Function;
use super::likeness::Lexicon;
use super::matching::matched;

/// How much of a hundred words two calls must have in common. That is less than a rename needs, since it
/// hides nothing.
pub(super) const ALIKE: usize = 80;

/// The names of the calls that hold an argument.
type Holders<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

/// What shows that one call became another. Each round adds to what the one before it takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    OnlyByAnArgument,
    All,
}

/// The new calls that may be what became of an old one, the best first.
struct Candidates {
    by_argument: Vec<usize>,
    by_words: Vec<usize>,
}

/// For each of the calls that are `gone` the one of the `new` ones that it became. Each of these stands for
/// one, and none has the name of the old one, or that would not be gone. `before` and `after` are all
/// functions of the two trees.
#[ensures(ret.len() == gone.len())]
#[ensures(ret.iter().flatten().collect::<BTreeSet<_>>().len() == ret.iter().flatten().count())]
#[ensures(ret.iter().flatten().all(|place| !new[*place].words.is_empty()))]
#[ensures(ret.iter().zip(gone).all(|(place, gone)| place.is_none_or(|place| new[place].name != gone.name)))]
#[test_ensures(super::tests::plain::are_successors(&ret, gone, new, (before, after)))]
pub(super) fn successors(
    gone: &[&Function],
    new: &[&Function],
    (before, after): (&[Function], &[Function]),
) -> Vec<Option<usize>> {
    let (before, after) = (holders(before), holders(after));
    let by_argument = |call: &Function| {
        let shared = arguments(call).filter_map(|argument| {
            only(before.get(argument))?;
            only(after.get(argument))
        });
        let names: BTreeSet<_> = shared.collect();
        // A test that is no call can have the name of one.
        let is_one = |place: &usize| is_call(new[*place]) && names.contains(&*new[*place].name);
        (0..new.len()).filter(is_one).collect()
    };
    // What is no call has no words that could be alike.
    let names = new
        .iter()
        .map(|one| if is_call(one) { &*one.name } else { "" });
    let lexicon = Lexicon::of(names, ALIKE);
    let by_words = |call: &Function| {
        if is_call(call) {
            lexicon.alike(&call.name)
        } else {
            Vec::new()
        }
    };
    let candidates = gone.iter().map(|call| Candidates {
        by_argument: by_argument(call),
        by_words: by_words(call),
    });
    let candidates: Vec<_> = candidates.collect();
    let wishes = |round: &Round, asker: usize| {
        let Candidates {
            by_argument,
            by_words,
        } = &candidates[asker];
        let more = by_words.iter().filter(|_| *round == Round::All);
        by_argument.iter().chain(more).copied().collect()
    };
    let became = matched(gone.len(), &[Round::OnlyByAnArgument, Round::All], wishes);
    (0..gone.len())
        .map(|place| became.get(&place).copied())
        .collect()
}

fn is_call(function: &Function) -> bool {
    !function.words.is_empty()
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
