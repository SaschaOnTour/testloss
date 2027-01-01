//! Calls of functions and macros, and where the expression or the path begins that one belongs to.

use proc_macro2::{Delimiter, Ident, TokenTree};

use super::tokens::{group, is_brace, is_punct, outside_angles};

/// The words that stand before an expression and are no part of it.
const BEFORE: [&str; 6] = ["return", "if", "while", "match", "in", "else"];

/// A call: what it is called on and by which path, as `users[0].`, and then the rest from its name to
/// its arguments, as `assert_valid::<A>(…)`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Call<'t> {
    pub(super) on: &'t [TokenTree],
    pub(super) named: &'t [TokenTree],
}

/// The call whose name `tokens` begin with, if it is one. What it is called on ends `before`.
pub(super) fn call<'t>(before: &'t [TokenTree], tokens: &'t [TokenTree]) -> Option<Call<'t>> {
    let (_, behind_name) = tokens.split_first()?;
    let arguments = match behind_name {
        [TokenTree::Group(_), ..] => behind_name,
        _ => behind_turbofish(behind_name)?,
    };
    let (first, behind) = arguments.split_first()?;
    group(Some(first), Delimiter::Parenthesis)?;
    let (named, _) = tokens.split_at(tokens.len() - behind.len());
    Some(Call {
        on: receiver(before),
        named,
    })
}

/// What stands behind `::<…>`.
fn behind_turbofish(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    let [one, two, generics @ ..] = tokens else {
        return None;
    };
    let opens = generics.first().is_some_and(|first| is_punct(first, '<'));
    let is_turbofish = is_punct(one, ':') && is_punct(two, ':') && opens;
    let end = outside_angles(generics, |token| matches!(token, TokenTree::Group(_)))?;
    is_turbofish.then_some(generics.split_at(end).1)
}

/// The end of `before` that belongs to the expression behind it.
fn receiver(before: &[TokenTree]) -> &[TokenTree] {
    let belongs = |token: &&TokenTree| match token {
        TokenTree::Punct(sign) => !";,=|&#".contains(sign.as_char()),
        TokenTree::Ident(word) => BEFORE.iter().all(|before| *word != before),
        TokenTree::Group(_) | TokenTree::Literal(_) => !is_brace(token),
    };
    let length = before.iter().rev().take_while(belongs).count();
    let (others, receiver) = before.split_at(before.len() - length);
    match (others.last(), receiver) {
        // The `[…]` of an attribute, and the second half of `=>`.
        (Some(TokenTree::Punct(sign)), [_, own @ ..]) if sign.as_char() == '#' => own,
        (_, [TokenTree::Punct(sign), own @ ..]) if sign.as_char() == '>' => own,
        _ => receiver,
    }
}

/// The path before the name of a macro, as `insta::`. That of a macro of the standard library is left
/// out, since it names the same one without.
pub(super) fn path(before: &[TokenTree]) -> &[TokenTree] {
    let mut others = before;
    let mut names = Vec::new();
    while let Some((rest, [one, two])) = others.split_last_chunk()
        && is_punct(one, ':')
        && is_punct(two, ':')
    {
        others = match rest {
            [rest @ .., TokenTree::Ident(name)] if is_in_paths(name) => {
                names.push(name.to_string());
                rest
            }
            // The `::` in front of a path has no name before it, but perhaps a `return`.
            _ => rest,
        };
    }
    if matches!(&names[..], [only] if only == "std" || only == "core") {
        &[]
    } else {
        before.split_at(others.len()).1
    }
}

/// Whether the word can stand in a path, as all do but most keywords.
fn is_in_paths(word: &Ident) -> bool {
    let is_keyword = syn::parse2::<Ident>(TokenTree::from(word.clone()).into()).is_err();
    !is_keyword || word == "crate" || word == "self" || word == "super"
}
