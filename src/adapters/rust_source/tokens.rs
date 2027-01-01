//! Questions about single tokens.

use proc_macro2::{Delimiter, Group, Ident, TokenTree};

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

pub(super) fn ident(token: Option<&TokenTree>) -> Option<&Ident> {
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
