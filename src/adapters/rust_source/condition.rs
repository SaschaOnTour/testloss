//! Reads the conditions of a build from the tokens of a `cfg(…)`.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

use super::text::normalised;
use super::tokens::{group, is_punct};
use crate::domain::condition::Condition;

/// The one that is written in a `cfg(…)`.
pub(super) fn condition(written: &[TokenTree]) -> Condition {
    let name = written.first().map_or(String::new(), ToString::to_string);
    let parts = || parts(group(written.get(1), Delimiter::Parenthesis));
    match name.as_str() {
        "true" => Condition::Is(true),
        "false" => Condition::Is(false),
        "not" => Condition::All(parts()).opposite(),
        "all" => Condition::All(parts()),
        "any" => Condition::Any(parts()),
        _ => Condition::OfTheBuild(normalised(written.iter().cloned().collect())),
    }
}

/// The one in these brackets.
pub(super) fn within(brackets: &Group) -> Condition {
    condition(&brackets.stream().into_iter().collect::<Vec<_>>())
}

/// The conditions between the commas.
fn parts(list: Option<&Group>) -> Vec<Condition> {
    let list = list.map_or(TokenStream::new(), Group::stream);
    let list: Vec<_> = list.into_iter().collect();
    let parts = list.split(|token| is_punct(token, ','));
    let parts = parts.filter(|part| !part.is_empty());
    parts.map(condition).collect()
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
            (within(condition), others)
        }
        block => (Condition::Is(true), block),
    };
    let (block, behind) = from_block.split_first()?;
    let block = group(Some(block), Delimiter::Brace)?;
    Some((condition, block, behind))
}
