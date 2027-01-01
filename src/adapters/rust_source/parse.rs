//! From the bytes of a file to tokens that are known to be Rust. Strings are one token each and
//! comments are none, so neither is read as code (INV-7).

use proc_macro2::{LineColumn, Span, TokenStream, TokenTree};

use crate::domain::files::File;
use crate::ports::source_reader::Unreadable;

/// How deep brackets may stand in each other. No code comes near it, and deeper ones would end the
/// program for lack of stack instead of naming the file.
pub(super) const DEEPEST: usize = 1_000;

/// The tokens of the file and its syntax tree, or where and why it is no Rust.
pub(super) fn parsed(file: &File) -> Result<(TokenStream, syn::File), Unreadable> {
    let source = text(file)?;
    let tokens: TokenStream = without_shebang(source)
        .parse()
        .map_err(|e: proc_macro2::LexError| at_span(file, e.span(), &e.to_string()))?;
    if let Some(place) = too_deep(&tokens) {
        return Err(at_span(
            file,
            place,
            "brackets stand too deep in each other",
        ));
    }
    let tree = syn::parse2(tokens.clone()).map_err(|e| at_span(file, e.span(), &e.to_string()))?;
    Ok((tokens, tree))
}

pub(super) fn text(file: &File) -> Result<&str, Unreadable> {
    std::str::from_utf8(&file.content).map_err(|e| behind(file, e.valid_up_to(), &e.to_string()))
}

/// Says that the file cannot be read any further than its first `length` bytes.
pub(super) fn behind(file: &File, length: usize, cause: &str) -> Unreadable {
    let readable = file.content.get(..length).unwrap_or_default();
    at(file, end_of(readable), cause)
}

/// Where brackets stand deeper than [`DEEPEST`], if anywhere. It goes without recursion.
fn too_deep(tokens: &TokenStream) -> Option<Span> {
    let mut open = vec![(tokens.clone(), 0)];
    while let Some((tokens, depth)) = open.pop() {
        for token in tokens {
            match token {
                TokenTree::Group(group) if depth == DEEPEST => return Some(group.span_open()),
                TokenTree::Group(group) => open.push((group.stream(), depth + 1)),
                _ => {}
            }
        }
    }
    None
}

/// The source without a byte order mark and a `#!` line, whose line break stays so that lines count
/// as they did. `#![` begins an attribute.
fn without_shebang(source: &str) -> &str {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let is_shebang = |rest: &str| !rest.trim_start().starts_with('[');
    if source.strip_prefix("#!").is_some_and(is_shebang) {
        source.find('\n').map_or("", |end| &source[end..])
    } else {
        source
    }
}

/// The place behind the last byte.
fn end_of(text: &[u8]) -> LineColumn {
    let mut lines = text.split(|byte| *byte == b'\n');
    let last = lines.next_back().unwrap_or_default();
    LineColumn {
        line: lines.count() + 1,
        column: String::from_utf8_lossy(last).chars().count(),
    }
}

fn at_span(file: &File, span: Span, cause: &str) -> Unreadable {
    at(file, span.start(), cause)
}

fn at(file: &File, place: LineColumn, cause: &str) -> Unreadable {
    Unreadable {
        file: file.path.clone(),
        line: place.line,
        column: place.column + 1,
        cause: cause.to_owned(),
    }
}
