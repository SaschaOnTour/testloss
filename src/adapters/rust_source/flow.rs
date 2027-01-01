//! Which statements of a block are never reached.

use proc_macro2::{Delimiter, Group, TokenTree};

use super::branches::Choice;
use super::items::{group, is_brace, is_punct};
use crate::domain::choice::always_leaves;

/// What of the block comes before the end of the first statement that nothing passes, and what is
/// behind it.
pub(super) fn split_at_end(block: &[TokenTree]) -> (&[TokenTree], &[TokenTree]) {
    let behind = behind_end(block).unwrap_or_default();
    block.split_at(block.len() - behind.len())
}

/// What stands behind the first statement that nothing passes, if there is one.
fn behind_end(block: &[TokenTree]) -> Option<&[TokenTree]> {
    let mut rest = Some(block);
    while let Some(statement) = rest {
        let behind = behind_leaving(statement);
        if behind.is_some() {
            return behind;
        }
        rest = next_statement(statement);
    }
    None
}

/// What may be the next statement. A block ends one, though something may follow that belongs to it.
fn next_statement(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    let mut rest = tokens;
    while let [first, behind @ ..] = rest {
        rest = behind;
        if is_brace(first) || is_punct(first, ';') {
            return Some(rest);
        }
    }
    None
}

/// What stands behind the statement that the tokens begin with, if nothing passes it.
fn behind_leaving(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    match tokens {
        [TokenTree::Ident(word), value @ ..] if word == "return" => Some(behind_return(value)),
        [TokenTree::Ident(word), block @ ..] if word == "unsafe" => behind_block(block),
        _ => behind_choice(tokens).or_else(|| behind_block(tokens)),
    }
}

/// What is returned is still computed.
fn behind_return(value: &[TokenTree]) -> &[TokenTree] {
    let end = value.iter().position(|token| is_punct(token, ';'));
    end.map_or(&[], |end| value.split_at(end).1)
}

/// What stands behind a block that is left for good.
fn behind_block(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    let (first, behind) = tokens.split_first()?;
    let block = group(Some(first), Delimiter::Brace).filter(|block| leaves(block));
    block.map(|_| behind)
}

/// What stands behind an `if` of which one branch is always taken and each is left for good. A loop can
/// also end by a `break`.
fn behind_choice(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    let choice = Choice::of(tokens).filter(|choice| !choice.is_loop)?;
    let leaving: Vec<_> = choice.blocks.iter().map(|block| leaves(block)).collect();
    always_leaves(&choice.conditions, &leaving).then_some(choice.behind)
}

fn leaves(block: &Group) -> bool {
    behind_end(&block.stream().into_iter().collect::<Vec<_>>()).is_some()
}
