//! Splits tokens into the few things the walk is interested in.

use proc_macro2::{Delimiter, Group, Ident, TokenTree};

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
    /// `name(…)` or `name::<…>(…)`. The arguments follow as a group of their own.
    Call {
        name: &'t Ident,
        arguments: &'t Group,
    },
    /// What stands under `if false` or `while false`.
    NeverRun(&'t Group),
    Group(&'t Group),
}

/// An item with the contents of the `#[…]` above it.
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
    for step in steps(tokens) {
        match step {
            Step::Attribute(content) => attributes.push(content),
            Step::Qualifier => {}
            Step::Other => attributes.clear(),
            Step::Item(item) => items.push(Attributed {
                attributes: std::mem::take(&mut attributes),
                item,
            }),
        }
    }
    items
}

fn steps(tokens: &[TokenTree]) -> impl Iterator<Item = Step<'_>> {
    let mut rest = tokens;
    std::iter::from_fn(move || {
        let (step, length) = step(rest)?;
        rest = rest.get(length..).unwrap_or_default();
        Some(step)
    })
}

/// The step the tokens begin with, and how many of them it takes up.
fn step(tokens: &[TokenTree]) -> Option<(Step<'_>, usize)> {
    let first = tokens.first()?;
    let step = match first {
        TokenTree::Punct(p) if p.as_char() == '#' => attribute(tokens),
        TokenTree::Ident(word) if word == "fn" => function(tokens),
        TokenTree::Ident(word) if word == "mod" => module(tokens),
        TokenTree::Ident(word) if word == "pub" => Some(visibility(tokens)),
        TokenTree::Ident(word) if word == "if" || word == "while" => never_run(tokens),
        TokenTree::Ident(word) => macro_call(word, tokens).or_else(|| call(word, tokens)),
        TokenTree::Group(group) => Some((Step::Item(Item::Group(group)), ONE)),
        // The `"C"` of `extern "C" fn`.
        TokenTree::Literal(_) => Some((Step::Qualifier, ONE)),
        TokenTree::Punct(_) => None,
    };
    Some(step.unwrap_or_else(|| (alone(first), ONE)))
}

fn alone(token: &TokenTree) -> Step<'_> {
    const QUALIFIERS: [&str; 6] = ["async", "const", "unsafe", "safe", "extern", "default"];
    match token {
        TokenTree::Ident(word) if QUALIFIERS.iter().any(|q| word == q) => Step::Qualifier,
        _ => Step::Other,
    }
}

fn attribute(tokens: &[TokenTree]) -> Option<(Step<'_>, usize)> {
    let content = group(tokens.get(1), Delimiter::Bracket)?;
    Some((Step::Attribute(content), TWO))
}

/// `pub` or `pub(crate)`
fn visibility(tokens: &[TokenTree]) -> (Step<'_>, usize) {
    let within = group(tokens.get(1), Delimiter::Parenthesis);
    (Step::Qualifier, within.map_or(ONE, |_| TWO))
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

fn never_run(tokens: &[TokenTree]) -> Option<(Step<'_>, usize)> {
    let is_false = ident(tokens.get(1)).is_some_and(|word| word == "false");
    let body = group(tokens.get(TWO), Delimiter::Brace).filter(|_| is_false)?;
    Some((Step::Item(Item::NeverRun(body)), THREE))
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

fn call<'t>(name: &'t Ident, tokens: &'t [TokenTree]) -> Option<(Step<'t>, usize)> {
    let behind = tokens.get(1..)?;
    let arguments = group(behind.first(), Delimiter::Parenthesis).or_else(|| turbofish(behind))?;
    Some((Step::Item(Item::Call { name, arguments }), ONE))
}

/// The arguments behind `::<…>`.
fn turbofish(tokens: &[TokenTree]) -> Option<&Group> {
    let [_, _, generics @ ..] = tokens else {
        return None;
    };
    let end = outside_angles(generics, |token| matches!(token, TokenTree::Group(_)))?;
    group(generics.get(end), Delimiter::Parenthesis).filter(|_| begins(tokens, "::<"))
}

fn begins(tokens: &[TokenTree], signs: &str) -> bool {
    let mut signs = signs.chars().zip(tokens);
    signs.all(|(sign, token)| is_punct(token, sign))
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
fn outside_angles(tokens: &[TokenTree], wanted: impl Fn(&TokenTree) -> bool) -> Option<usize> {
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
