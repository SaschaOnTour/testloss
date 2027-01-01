//! What a fast search has to come to, said the plain and slow way. The contracts of the searches ask it in
//! tests only, since there each thing is held against each other one.

use std::collections::BTreeSet;
use std::ptr;

use crate::domain::fates::Fates;
use crate::domain::function::Function;
use crate::domain::likeness::{likeness, words};
use crate::domain::successors::ALIKE;

/// Whether each call that is named may be what became of the old one, and no other one that may be is free
/// where none is named.
pub(in crate::domain) fn are_successors(
    named: &[Option<usize>],
    gone: &[&Function],
    new: &[&Function],
    trees: (&[Function], &[Function]),
) -> bool {
    named.iter().zip(gone).all(|(place, old)| match place {
        Some(place) => may_be(old, new[*place], trees),
        None => (0..new.len())
            .filter(|place| may_be(old, new[*place], trees))
            .all(|place| named.contains(&Some(place))),
    })
}

fn may_be(old: &Function, new: &Function, (before, after): (&[Function], &[Function])) -> bool {
    let is_only = |tree: &[Function], argument: &str, call: &Function| {
        let holds = |one: &&Function| one.words.iter().skip(1).any(|word| word == argument);
        let names: BTreeSet<_> = tree.iter().filter(holds).map(|one| &one.name).collect();
        names.into_iter().eq([&call.name])
    };
    let mut arguments = old.words.iter().skip(1);
    let shares_one =
        arguments.any(|argument| is_only(before, argument, old) && is_only(after, argument, new));
    let are_calls = !old.words.is_empty() && !new.words.is_empty();
    are_calls && (shares_one || likeness(&words(&old.name), &words(&new.name)) >= ALIKE)
}

/// Whether it checks something and stands for no old one.
pub(in crate::domain) fn is_free(new: &Function, sides: [&Fates; 2]) -> bool {
    let pairs = sides
        .into_iter()
        .flat_map(|side| side.same_name.iter().chain(&side.renamed));
    new.is_check() && !pairs.into_iter().any(|pair| ptr::eq(pair.after, new))
}
