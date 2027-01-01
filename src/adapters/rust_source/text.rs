//! Tokens as text that formatting and comments do not change (INV-4).

use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};

use super::tokens::is_punct;

/// The tokens with a space between them, without a comma that ends a list: rustfmt adds and
/// removes those.
pub(super) fn normalised(tokens: TokenStream) -> String {
    let tokens: Vec<_> = tokens.into_iter().collect();
    let words: Vec<_> = without_last_comma(&tokens).iter().map(word).collect();
    words.join(" ")
}

/// The tokens in one line, with a space where there is any between them in the file and without comments.
pub(super) fn as_written(tokens: TokenStream) -> String {
    let mut line = String::new();
    let mut end = None;
    for (word, span) in words_and_places(tokens) {
        if end.is_some_and(|end| end != span.start()) {
            line.push(' ');
        }
        line.push_str(&word);
        end = Some(span.end());
    }
    line
}

/// Each bracket and each other token by itself.
fn words_and_places(tokens: TokenStream) -> Vec<(String, Span)> {
    let words = tokens.into_iter().flat_map(|token| match token {
        TokenTree::Group(group) => {
            let (open, close) = signs(group.delimiter());
            let mut words = vec![(open.to_owned(), group.span_open())];
            words.extend(words_and_places(group.stream()));
            words.push((close.to_owned(), group.span_close()));
            words
        }
        // A string can have several lines.
        other => vec![(other.to_string().replace('\n', "\\n"), other.span())],
    });
    words.collect()
}

/// The brackets that stand around a group.
fn signs(delimiter: Delimiter) -> (&'static str, &'static str) {
    match delimiter {
        Delimiter::Parenthesis => ("(", ")"),
        Delimiter::Brace => ("{", "}"),
        Delimiter::Bracket => ("[", "]"),
        Delimiter::None => ("", ""),
    }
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
    let (open, close) = signs(group.delimiter());
    format!("{open}{}{close}", normalised(group.stream()))
}

fn without_last_comma(tokens: &[TokenTree]) -> &[TokenTree] {
    match tokens.split_last() {
        Some((last, rest)) if is_punct(last, ',') => rest,
        _ => tokens,
    }
}
