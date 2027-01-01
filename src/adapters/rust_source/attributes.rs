//! What the attributes of a function say about it as a test.

use proc_macro2::{Delimiter, Group, Ident, Literal, TokenTree};

use super::cfg::Holds;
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

/// One attribute, and when it is there.
struct Attribute {
    tokens: Vec<TokenTree>,
    holds: Holds,
}

/// Reads the contents of `#[…]` groups.
pub(super) fn marks(attributes: &[&Group], vocabulary: &Vocabulary) -> Marks {
    let attributes = set(attributes);
    let ignored = attributes.iter().map(Attribute::ignored).max();
    let makes_a_test = |a: &&Attribute| vocabulary.is_test_attribute(&a.name());
    let test: Vec<_> = attributes.iter().filter(makes_a_test).collect();
    Marks {
        is_test: !test.is_empty(),
        should_panic: attributes.iter().any(|a| a.name() == "should_panic"),
        ignored: ignored.unwrap_or_default().max(not_a_test(&test)),
        cases: attributes.iter().filter(|a| a.is_case()).count(),
    }
}

/// How far a test is none for want of its attribute. Of several, each is meant for the builds that
/// the others leave out.
fn not_a_test(attributes: &[&Attribute]) -> Ignored {
    match attributes {
        [only] => only.holds.leaves_out(),
        _ => Ignored::Never,
    }
}

/// The attributes that are there in some build, those that `cfg_attr` sets included.
fn set(attributes: &[&Group]) -> Vec<Attribute> {
    let tokens = attributes.iter().map(|a| a.stream().into_iter().collect());
    let mut open: Vec<_> = tokens
        .map(|tokens| Attribute {
            tokens,
            holds: Holds::Always,
        })
        .collect();
    let mut set = Vec::new();
    while let Some(attribute) = open.pop() {
        match attribute.set_by_cfg_attr() {
            Some(inner) => open.extend(inner),
            None => set.push(attribute),
        }
    }
    set.retain(|attribute| attribute.holds > Holds::Never);
    set
}

impl Attribute {
    /// The names of its path.
    fn path(&self) -> Vec<&Ident> {
        let in_path =
            |token: &&TokenTree| matches!(token, TokenTree::Ident(_)) || is_punct(token, ':');
        let path = self.tokens.iter().take_while(in_path);
        let names = path.filter_map(|token| match token {
            TokenTree::Ident(name) => Some(name),
            _ => None,
        });
        names.collect()
    }

    /// The last name of its path.
    fn name(&self) -> String {
        self.path()
            .last()
            .map_or(String::new(), ToString::to_string)
    }

    /// Whether it is a `#[case]`, which can have a name of its own behind it: `#[case::empty]`.
    fn is_case(&self) -> bool {
        self.path().iter().any(|name| *name == "case")
    }

    /// How far it switches a test off.
    fn ignored(&self) -> Ignored {
        match &self.tokens[..] {
            [TokenTree::Ident(name), ..] if name == "ignore" => self.holds.ignores(),
            [TokenTree::Ident(name), TokenTree::Group(condition), ..] if name == "cfg" => {
                let condition: Vec<_> = condition.stream().into_iter().collect();
                self.holds.ignores().min(Holds::of(&condition).leaves_out())
            }
            _ => Ignored::Never,
        }
    }

    /// The file that it names, if it is a `path = "…"`.
    fn path_named(&self) -> Option<String> {
        match &self.tokens[..] {
            [TokenTree::Ident(name), _, TokenTree::Literal(path)] if name == "path" => string(path),
            _ => None,
        }
    }

    /// The attributes in `cfg_attr(condition, …)`, if it is one.
    fn set_by_cfg_attr(&self) -> Option<Vec<Self>> {
        let [TokenTree::Ident(name), rest @ ..] = &self.tokens[..] else {
            return None;
        };
        let list = group(rest.first(), Delimiter::Parenthesis).filter(|_| name == "cfg_attr")?;
        let list: Vec<_> = list.stream().into_iter().collect();
        let mut parts = list.split(|token| is_punct(token, ','));
        let holds = self.holds.min(Holds::of(parts.next()?));
        let attribute = |tokens: &[TokenTree]| Self {
            tokens: tokens.to_vec(),
            holds,
        };
        Some(parts.map(attribute).collect())
    }
}

/// The files that a `mod name;` can mean, each with how far it is left out: those that a `path = "…"`
/// names, which `cfg_attr` can set for one platform each, and `None` for the usual one if there may be
/// no such attribute.
pub(super) fn files_named(attributes: &[&Group]) -> Vec<(Option<String>, Ignored)> {
    let set = set(attributes);
    let named = set.iter().filter_map(|attribute| {
        let path = attribute.path_named()?;
        Some((Some(path), attribute.holds.leaves_out()))
    });
    with_usual(named.collect())
}

/// The files, and the usual one if none of them is always named.
fn with_usual(mut files: Vec<(Option<String>, Ignored)>) -> Vec<(Option<String>, Ignored)> {
    let least = files.iter().map(|(_, ignored)| *ignored).min();
    match least {
        Some(Ignored::Never) => {}
        Some(_) => files.push((None, Ignored::Sometimes)),
        None => files.push((None, Ignored::Never)),
    }
    files
}

/// What a string says, however it is written.
pub(super) fn string(literal: &Literal) -> Option<String> {
    match syn::Lit::new(literal.clone()) {
        syn::Lit::Str(string) => Some(string.value()),
        _ => None,
    }
}
