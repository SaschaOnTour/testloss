//! Tokens as text that formatting and comments do not change (INV-4).

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

use super::items::is_punct;

/// The tokens with a space between them, without a comma that ends a list: rustfmt adds and
/// removes those.
pub(super) fn normalised(tokens: TokenStream) -> String {
    let tokens: Vec<_> = tokens.into_iter().collect();
    let words: Vec<_> = without_last_comma(&tokens).iter().map(word).collect();
    words.join(" ")
}

/// What stands between the commas.
pub(super) fn rows(list: &Group) -> Vec<String> {
    let tokens: Vec<_> = list.stream().into_iter().collect();
    let rows = without_last_comma(&tokens).split(|token| is_punct(token, ','));
    let rows = rows.map(|row| normalised(row.iter().cloned().collect()));
    rows.collect()
}

fn word(token: &TokenTree) -> String {
    match token {
        TokenTree::Group(group) => bracketed(group),
        other => other.to_string(),
    }
}

fn bracketed(group: &Group) -> String {
    let inside = normalised(group.stream());
    match group.delimiter() {
        Delimiter::Parenthesis => format!("({inside})"),
        Delimiter::Brace => format!("{{{inside}}}"),
        Delimiter::Bracket => format!("[{inside}]"),
        Delimiter::None => inside,
    }
}

fn without_last_comma(tokens: &[TokenTree]) -> &[TokenTree] {
    match tokens.split_last() {
        Some((last, rest)) if is_punct(last, ',') => rest,
        _ => tokens,
    }
}
