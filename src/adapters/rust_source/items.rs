//! Splits tokens into the few things the walk is interested in.

use std::ptr;

use proc_macro2::{Delimiter, Group, Ident, TokenTree};

use super::branches::{Branch, left_out};
use super::calls::{Call, call};

/// What stands at a place in the tokens.
#[derive(Clone, Copy, Debug)]
pub(super) enum Item<'t> {
    /// `fn name … { … }`
    Function {
        name: &'t Ident,
        body: &'t Group,
    },
    /// `mod name { … }`
    Module {
        name: &'t Ident,
        body: &'t Group,
    },
    /// `mod name;`
    File {
        name: &'t Ident,
    },
    /// `name!(…)`
    Macro {
        name: &'t Ident,
        body: &'t Group,
    },
    /// A call. Its arguments follow as a group of their own.
    Call {
        name: &'t Ident,
        call: Call<'t>,
    },
    /// A block of an `if`, with how far it is left out.
    LeftOut(Branch<'t>),
    Group(&'t Group),
}

/// An item with the contents of the `#[…]` above it, or above the statement it stands in.
#[derive(Debug)]
pub(super) struct Attributed<'t> {
    pub(super) attributes: Vec<&'t Group>,
    pub(super) item: Item<'t>,
}

/// One step through the tokens.
enum Step<'t> {
    Attribute(&'t Group),
    Item(Item<'t>),
    /// `pub`, `async` and the like, which stand between an attribute and its function.
    Qualifier,
    /// The end of a statement, or of one entry in a list.
    End,
    Other,
}

/// How many tokens the shapes below take up.
const ONE: usize = 1;
const TWO: usize = 2;
const THREE: usize = 3;

/// The items of a token list, in their order.
pub(super) fn items(tokens: &[TokenTree]) -> Vec<Attributed<'_>> {
    let mut items = Vec::new();
    let mut attributes = Vec::new();
    for (step, behind) in steps(tokens) {
        match step {
            Step::Attribute(content) => attributes.push(content),
            Step::Qualifier => {}
            // Only a condition counts for all of a statement.
            Step::Other => attributes.retain(|content| is_cfg(content)),
            Step::End => attributes.clear(),
            Step::Item(item) => {
                items.push(Attributed {
                    attributes: attributes.clone(),
                    item,
                });
                if item.is_last_of_statement(behind.first()) {
                    attributes.clear();
                }
            }
        }
    }
    items
}

fn is_cfg(attribute: &Group) -> bool {
    let first = attribute.stream().into_iter().next();
    ident(first.as_ref()).is_some_and(|word| word == "cfg")
}

impl Item<'_> {
    /// Whether nothing of the statement comes behind it, where `next` stands.
    fn is_last_of_statement(self, next: Option<&TokenTree>) -> bool {
        let has_braces = |group: &Group| group.delimiter() == Delimiter::Brace;
        let is_whole = match self {
            Self::Function { .. } | Self::Module { .. } | Self::File { .. } => true,
            Self::LeftOut((group, _)) | Self::Group(group) | Self::Macro { body: group, .. } => {
                has_braces(group)
            }
            Self::Call { .. } => false,
        };
        is_whole && ident(next).is_none_or(|word| word != "else")
    }
}

/// The steps, each with what follows it.
fn steps(tokens: &[TokenTree]) -> impl Iterator<Item = (Step<'_>, &[TokenTree])> {
    let mut at = 0;
    let left_out = left_out(tokens);
    std::iter::from_fn(move || {
        let (step, length) = step(tokens.split_at(at), &left_out)?;
        at += length;
        Some((step, tokens.get(at..).unwrap_or_default()))
    })
}

/// The step at a place of the tokens, and how many of them it takes up. `left_out` are the blocks that
/// are left out.
fn step<'t>(
    (before, tokens): (&'t [TokenTree], &'t [TokenTree]),
    left_out: &[Branch<'t>],
) -> Option<(Step<'t>, usize)> {
    let first = tokens.first()?;
    let step = match first {
        TokenTree::Punct(p) if p.as_char() == '#' => attribute(before, tokens),
        TokenTree::Ident(word) if word == "fn" => function(tokens),
        TokenTree::Ident(word) if word == "mod" => module(tokens),
        TokenTree::Ident(word) => macro_call(word, tokens).or_else(|| {
            let call = call(before, tokens)?;
            Some((Step::Item(Item::Call { name: word, call }), ONE))
        }),
        TokenTree::Group(block) => Some((Step::Item(group_item(block, left_out)), ONE)),
        TokenTree::Punct(p) if ";,".contains(p.as_char()) => Some((Step::End, ONE)),
        // The `"C"` of `extern "C" fn`.
        TokenTree::Literal(_) => Some((Step::Qualifier, ONE)),
        TokenTree::Punct(_) => None,
    };
    Some(step.unwrap_or_else(|| (alone(first), ONE)))
}

fn alone(token: &TokenTree) -> Step<'_> {
    const QUALIFIERS: [&str; 7] = [
        "pub", "async", "const", "unsafe", "safe", "extern", "default",
    ];
    match token {
        TokenTree::Ident(word) if QUALIFIERS.iter().any(|q| word == q) => Step::Qualifier,
        _ => Step::Other,
    }
}

fn group_item<'t>(block: &'t Group, left_out: &[Branch<'t>]) -> Item<'t> {
    let known = left_out.iter().find(|(known, _)| ptr::eq(*known, block));
    known.map_or(Item::Group(block), |known| Item::LeftOut(*known))
}

fn attribute<'t>(before: &[TokenTree], tokens: &'t [TokenTree]) -> Option<(Step<'t>, usize)> {
    let content = group(tokens.get(1), Delimiter::Bracket)?;
    // The condition of a branch within `cfg_if!`
    let is_condition = ident(before.last()).is_some_and(|word| word == "if");
    let step = if is_condition {
        Step::Other
    } else {
        Step::Attribute(content)
    };
    Some((step, TWO))
}

fn module(tokens: &[TokenTree]) -> Option<(Step<'_>, usize)> {
    let name = ident(tokens.get(1))?;
    let end = tokens.get(TWO)?;
    let item = match group(Some(end), Delimiter::Brace) {
        Some(body) => Item::Module { name, body },
        None if is_punct(end, ';') => Item::File { name },
        None => return None,
    };
    Some((Step::Item(item), THREE))
}

/// The contents of the `#![…]` that a file or a block begins with.
pub(super) fn inner_attributes(tokens: &[TokenTree]) -> Vec<&Group> {
    let attributes = tokens.chunks(THREE).map_while(|chunk| match chunk {
        [hash, _, content] if is_punct(hash, '#') => group(Some(content), Delimiter::Bracket),
        _ => None,
    });
    attributes.collect()
}

fn macro_call<'t>(name: &'t Ident, tokens: &'t [TokenTree]) -> Option<(Step<'t>, usize)> {
    match tokens {
        [_, bang, TokenTree::Group(body), ..] if is_punct(bang, '!') => {
            Some((Step::Item(Item::Macro { name, body }), THREE))
        }
        _ => None,
    }
}

/// A function with a body. Of one without, the name is stepped over, or it would read as a call.
fn function(tokens: &[TokenTree]) -> Option<(Step<'_>, usize)> {
    let name = ident(tokens.get(1))?;
    let rest = tokens.get(TWO..)?;
    let end = outside_angles(rest, |token| is_brace(token) || is_punct(token, ';'));
    let body = end.and_then(|end| group(rest.get(end), Delimiter::Brace));
    Some(match (body, end) {
        (Some(body), Some(end)) => (Step::Item(Item::Function { name, body }), end + THREE),
        _ => (Step::Other, TWO),
    })
}

/// Where the first `wanted` token stands that is not between `<` and `>`: a brace there is a
/// constant argument.
pub(super) fn outside_angles(
    tokens: &[TokenTree],
    wanted: impl Fn(&TokenTree) -> bool,
) -> Option<usize> {
    let mut depth = 0_usize;
    let mut before = None;
    for (index, token) in tokens.iter().enumerate() {
        if depth == 0 && wanted(token) {
            return Some(index);
        }
        match (before, sign(token)) {
            (_, Some('<')) => depth += 1,
            // The end of an arrow closes nothing.
            (Some('-'), Some('>')) => {}
            (_, Some('>')) => depth = depth.saturating_sub(1),
            _ => {}
        }
        before = sign(token);
    }
    None
}

pub(super) fn is_brace(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace)
}

/// Whether the token is this one sign.
pub(super) fn is_punct(token: &TokenTree, wanted: char) -> bool {
    sign(token) == Some(wanted)
}

fn sign(token: &TokenTree) -> Option<char> {
    match token {
        TokenTree::Punct(punct) => Some(punct.as_char()),
        _ => None,
    }
}

fn ident(token: Option<&TokenTree>) -> Option<&Ident> {
    match token {
        Some(TokenTree::Ident(ident)) => Some(ident),
        _ => None,
    }
}

/// The group if `token` is one in these delimiters.
pub(super) fn group(token: Option<&TokenTree>, delimiter: Delimiter) -> Option<&Group> {
    match token {
        Some(TokenTree::Group(group)) if group.delimiter() == delimiter => Some(group),
        _ => None,
    }
}
