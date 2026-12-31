//! What the attributes of a function say about it as a test.

use proc_macro2::{Delimiter, Group, Ident, TokenTree};

use super::items::{group, is_punct};
use super::vocabulary::Vocabulary;
use crate::domain::function::Ignored;

/// What was read from the attributes above a function.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub(super) is_test: bool,
    pub(super) should_panic: bool,
    pub(super) ignored: Ignored,
    /// How many `#[case]` there are.
    pub(super) cases: usize,
}

/// One attribute.
struct Attribute {
    /// The last name of its path.
    name: String,
    /// Whether it is a `#[case]`, which can have a name of its own behind it: `#[case::empty]`.
    is_case: bool,
    /// What it means if it is `ignore`: one that `cfg_attr` sets holds in some builds only.
    in_builds: Ignored,
}

/// Reads the contents of `#[…]` groups.
pub(super) fn marks(attributes: &[&Group], vocabulary: &Vocabulary) -> Marks {
    let attributes: Vec<_> = attributes.iter().flat_map(|a| read(a)).collect();
    let has = |name: &str| attributes.iter().any(|a| a.name == name);
    let ignored = attributes.iter().filter(|a| a.name == "ignore");
    let ignored = ignored.map(|a| a.in_builds);
    Marks {
        is_test: attributes
            .iter()
            .any(|a| vocabulary.is_test_attribute(&a.name)),
        should_panic: has("should_panic"),
        ignored: ignored.max().unwrap_or_default(),
        cases: attributes.iter().filter(|a| a.is_case).count(),
    }
}

/// The attribute, or those a `cfg_attr` sets.
fn read(content: &Group) -> Vec<Attribute> {
    let tokens: Vec<_> = content.stream().into_iter().collect();
    match set_by_cfg_attr(&tokens) {
        Some(inner) => named(&inner, Ignored::Sometimes),
        None => named(&[tokens], Ignored::Always),
    }
}

fn named(attributes: &[Vec<TokenTree>], in_builds: Ignored) -> Vec<Attribute> {
    let paths = attributes.iter().map(|tokens| path(tokens));
    let named = paths.filter_map(|path| {
        Some(Attribute {
            name: path.last()?.to_string(),
            is_case: path.iter().any(|name| *name == "case"),
            in_builds,
        })
    });
    named.collect()
}

/// The names of the path an attribute begins with.
fn path(attribute: &[TokenTree]) -> Vec<&Ident> {
    let in_path = |token: &&TokenTree| matches!(token, TokenTree::Ident(_)) || is_punct(token, ':');
    let path = attribute.iter().take_while(in_path);
    let names = path.filter_map(|token| match token {
        TokenTree::Ident(name) => Some(name),
        _ => None,
    });
    names.collect()
}

/// The attributes in `cfg_attr(condition, …)`, those of a nested one included.
fn set_by_cfg_attr(tokens: &[TokenTree]) -> Option<Vec<Vec<TokenTree>>> {
    let [TokenTree::Ident(name), rest @ ..] = tokens else {
        return None;
    };
    let list = group(rest.first(), Delimiter::Parenthesis).filter(|_| name == "cfg_attr")?;
    let tokens: Vec<_> = list.stream().into_iter().collect();
    let parts = tokens.split(|token| is_punct(token, ','));
    Some(parts.skip(1).map(<[TokenTree]>::to_vec).collect())
}
