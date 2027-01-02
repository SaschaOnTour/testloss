//! Which new call of a helper is what became of a vanished one.
//!
//! The arguments of such a call are its identity, so a call with another word in it is another one. But
//! mostly it is the old one, edited. It is taken for that if it shares an argument with the old one that
//! no third call holds, such as a label or the command that is tried, or if most of its words are the same.
//! Of several pairs that fit, the most alike goes first, whatever the calls are named: two expectations that
//! changed places share their labels and their results with two calls.
//! The edit is reported all the same: it can be the expected result that turned around.

use std::cell::OnceCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use contracts::ensures;

use super::function::Function;
use super::likeness::{ALL, Lexicon, likeness, words};
use super::matching::matched;

/// How much of a hundred words two calls must have in common. That is less than a rename needs, since it
/// hides nothing.
pub(super) const ALIKE: usize = 80;

/// The names of the calls that hold an argument.
type Holders<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

/// What shows that one call became another, with how much the two must be alike.
#[derive(Clone, Copy)]
enum Round {
    ByAnArgument(usize),
    /// Or by an argument, however much they are alike.
    ByWords(usize),
}

/// The strongest first. Each takes what the one before it takes, and the pairs that are a little less alike.
/// By their words it goes down to what is `least` in the lexicon.
fn rounds(least: usize) -> Vec<Round> {
    let levels = (0..=ALL).rev();
    let by_words = levels.clone().filter(|much| *much >= least);
    let by_argument = levels.map(Round::ByAnArgument);
    by_argument.chain(by_words.map(Round::ByWords)).collect()
}

/// The places of new calls, each with how much it is like the old one, the most alike first.
type Ranked = Vec<(Reverse<usize>, usize)>;

/// The new calls that may be what became of an old one.
struct Candidates {
    by_argument: Ranked,
    /// Those that are [`ALIKE`]. Only looked for when it is asked for: most calls find theirs by an argument.
    by_words: OnceCell<Ranked>,
}

impl Candidates {
    fn in_the(&self, round: Round, by_words: impl FnOnce() -> Ranked) -> Vec<usize> {
        match round {
            Round::ByAnArgument(least) => at_least(least, &self.by_argument).collect(),
            Round::ByWords(least) => {
                let by_argument = self.by_argument.iter().map(|(_, place)| *place);
                let by_words = self.by_words.get_or_init(by_words);
                by_argument.chain(at_least(least, by_words)).collect()
            }
        }
    }
}

fn at_least(least: usize, ranked: &Ranked) -> impl Iterator<Item = usize> {
    let enough = ranked.iter().take_while(move |(much, _)| much.0 >= least);
    enough.map(|(_, place)| *place)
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
    // A test that is no call can have the name of one, and has no words that could be alike.
    let names = new
        .iter()
        .map(|one| if is_call(one) { &*one.name } else { "" });
    let names: Vec<_> = names.collect();
    let mut places: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (place, name) in names.iter().enumerate() {
        places.entry(name).or_default().push(place);
    }
    let by_argument = |call: &Function| {
        let shared = arguments(call).filter_map(|argument| {
            only(before.get(argument))?;
            only(after.get(argument))
        });
        let shared: BTreeSet<_> = shared.collect();
        let old = words(&call.name);
        let much = |name: &str| Reverse(likeness(&old, &words(name)));
        let places = shared
            .into_iter()
            .filter_map(|name| places.get_key_value(name));
        let places = places.flat_map(|(name, places)| {
            let much = much(name);
            places.iter().map(move |place| (much, *place))
        });
        let mut places: Vec<_> = places.collect();
        places.sort_unstable();
        places
    };
    let lexicon = Lexicon::of(&names, ALIKE);
    let candidates = gone.iter().map(|call| Candidates {
        by_argument: by_argument(call),
        by_words: OnceCell::new(),
    });
    let candidates: Vec<_> = candidates.collect();
    let wishes = |round: &Round, asker: usize| {
        let call = gone[asker];
        candidates[asker].in_the(*round, || {
            if is_call(call) {
                lexicon.alike(&call.name)
            } else {
                Ranked::new()
            }
        })
    };
    let became = matched(gone.len(), &rounds(lexicon.least), wishes);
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
