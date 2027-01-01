//! The branches of an `if` or a `while`, and what is certain about their conditions.

use proc_macro2::{Delimiter, Group, Ident, Spacing, TokenTree};

use super::cfg;
use super::items::{group, is_brace, is_punct};
use crate::domain::choice::{all, any, branches};
use crate::domain::function::Ignored;

/// An `if` or a `while` with all its branches.
pub(super) struct Choice<'t> {
    /// Whether it may run its block again, or be left by a `break`.
    pub(super) is_loop: bool,
    pub(super) conditions: Vec<Option<bool>>,
    pub(super) blocks: Vec<&'t Group>,
    /// The tokens behind the last block.
    pub(super) behind: &'t [TokenTree],
}

/// A block and how far it is left out.
pub(super) type Branch<'t> = (&'t Group, Ignored);

impl<'t> Choice<'t> {
    /// The one that the tokens begin with, if they do.
    pub(super) fn of(tokens: &'t [TokenTree]) -> Option<Self> {
        let condition = behind_word(tokens, "if");
        let mut choice = Self {
            is_loop: condition.is_none(),
            conditions: Vec::new(),
            blocks: Vec::new(),
            behind: tokens,
        };
        let mut next = condition.or_else(|| behind_word(tokens, "while"));
        while let Some((condition, block, behind)) = next.and_then(split_at_block) {
            // An `else` has none.
            let truth = Some(condition).filter(|condition| !condition.is_empty());
            choice
                .conditions
                .push(truth.map_or(Some(true), self::truth));
            choice.blocks.push(block);
            choice.behind = behind;
            let or = behind_word(behind, "else");
            next = or.map(|or| behind_word(or, "if").unwrap_or(or));
        }
        (!choice.blocks.is_empty()).then_some(choice)
    }

    /// The blocks, each with how far it is left out.
    fn left_out(&self) -> impl Iterator<Item = Branch<'t>> {
        let branches = branches(&self.conditions).into_iter();
        let blocks = self.blocks.clone().into_iter();
        blocks.zip(branches.map(|branch| branch.body))
    }
}

/// The tokens behind this word, if they begin with it.
fn behind_word<'t>(tokens: &'t [TokenTree], wanted: &str) -> Option<&'t [TokenTree]> {
    match tokens {
        [TokenTree::Ident(word), behind @ ..] if word == wanted => Some(behind),
        _ => None,
    }
}

/// What stands before the first block, the block and what follows it.
fn split_at_block(tokens: &[TokenTree]) -> Option<(&[TokenTree], &Group, &[TokenTree])> {
    let (before, from_block) = tokens.split_at(tokens.iter().position(is_brace)?);
    match from_block {
        [TokenTree::Group(block), behind @ ..] => Some((before, block, behind)),
        _ => None,
    }
}

/// The blocks among the tokens that are left out, whatever the conditions around them say.
pub(super) fn left_out(tokens: &[TokenTree]) -> Vec<Branch<'_>> {
    let mut left_out = Vec::new();
    let mut rest = tokens;
    while let [_, others @ ..] = rest {
        let choice = Choice::of(rest);
        left_out.extend(choice.iter().flat_map(Choice::left_out));
        rest = choice.map_or(others, |choice| choice.behind);
    }
    left_out
}

/// The content of the `#[…]` that the tokens begin with, if they do.
fn attribute(tokens: &[TokenTree]) -> Option<&Group> {
    match tokens {
        [sign, content, ..] if is_punct(sign, '#') => group(Some(content), Delimiter::Bracket),
        _ => None,
    }
}

/// Whether the condition holds, if that is the same in every run.
pub(super) fn truth(condition: &[TokenTree]) -> Option<bool> {
    let alternatives = operands(condition, '|').into_iter();
    any(&alternatives.map(conjunction).collect::<Vec<_>>())
}

fn conjunction(condition: &[TokenTree]) -> Option<bool> {
    let parts = operands(condition, '&').into_iter();
    all(&parts.map(operand).collect::<Vec<_>>())
}

fn operand(condition: &[TokenTree]) -> Option<bool> {
    match condition {
        [TokenTree::Ident(word)] => constant(word),
        [TokenTree::Group(group)] if group.delimiter() != Delimiter::Bracket => within(group),
        [not, rest @ ..] if is_punct(not, '!') => opposite(rest),
        _ => attribute(condition).and_then(cfg::truth),
    }
}

fn within(brackets: &Group) -> Option<bool> {
    truth(&brackets.stream().into_iter().collect::<Vec<_>>())
}

fn opposite(condition: &[TokenTree]) -> Option<bool> {
    operand(condition).map(|holds| !holds)
}

fn constant(word: &Ident) -> Option<bool> {
    match word.to_string().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// What stands between `&&` or `||`, of which `sign` is one half.
fn operands(condition: &[TokenTree], sign: char) -> Vec<&[TokenTree]> {
    let mut operands = Vec::new();
    let mut rest = condition;
    while let Some((operand, behind)) = split_at_operator(rest, sign) {
        operands.push(operand);
        rest = behind;
    }
    operands.push(rest);
    operands
}

/// What stands before and behind the first operator. At the beginning and behind another sign the two
/// are a reference or a closure.
fn split_at_operator(tokens: &[TokenTree], sign: char) -> Option<(&[TokenTree], &[TokenTree])> {
    let is_operator = |two: &[TokenTree]| match two {
        [TokenTree::Punct(before), _] if !"?>".contains(before.as_char()) => false,
        [_, TokenTree::Punct(first)] => {
            first.as_char() == sign && first.spacing() == Spacing::Joint
        }
        _ => false,
    };
    let last = tokens.windows(2).position(is_operator)?;
    let (operand, from_operator) = tokens.split_at(last + 1);
    match from_operator {
        [_, _, behind @ ..] => Some((operand, behind)),
        _ => None,
    }
}
