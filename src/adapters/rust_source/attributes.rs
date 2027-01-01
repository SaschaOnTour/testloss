//! What the attributes of a function say about it as a test.

use proc_macro2::{Delimiter, Group, Ident, Literal, TokenStream, TokenTree};

use super::condition::{condition, within};
use super::tokens::{group, is_punct};
use super::vocabulary::Vocabulary;
use crate::domain::condition::Condition;

/// What was read from the attributes above a function.
#[derive(Clone, Debug)]
pub(super) struct Marks {
    pub(super) is_test: bool,
    /// When it has to panic.
    pub(super) should_panic: Condition,
    /// When a test run runs it, as far as its marks say. That it is built is another matter.
    pub(super) runs: Condition,
    /// How many `#[case]` there are.
    pub(super) cases: usize,
}

/// One attribute, and when it is there.
pub(super) struct Attribute {
    pub(super) written: Written,
    pub(super) there: Condition,
    /// The conditions of the `cfg_attr` that set it, the outermost first.
    pub(super) under: Vec<TokenStream>,
}

/// What stands in the brackets of an attribute.
pub(super) struct Written(Vec<TokenTree>);

/// Reads the contents of `#[…]` groups.
pub(super) fn marks(attributes: &[&Group], vocabulary: &Vocabulary) -> Marks {
    let attributes = set_in_tests(attributes);
    let there = |is_one: &dyn Fn(&Written) -> bool| {
        let those = attributes.iter().filter(|a| is_one(&a.written));
        those.map(|a| a.there.clone()).collect::<Vec<_>>()
    };
    let as_test = there(&|a| vocabulary.is_test_attribute(&a.name()));
    let ignored = Condition::Any(there(&Written::is_ignore)).opposite();
    Marks {
        is_test: !as_test.is_empty(),
        should_panic: Condition::Any(there(&|a| a.name() == "should_panic")),
        // Without an attribute it is a test by its name or its place, if at all.
        runs: if as_test.is_empty() {
            ignored
        } else {
            ignored.and(Condition::Any(as_test))
        },
        cases: attributes.iter().filter(|a| a.written.is_case()).count(),
    }
}

/// What has to hold for that to be built what the attributes stand above.
pub(super) fn built(attributes: &[&Group]) -> Vec<Condition> {
    let attributes = set(attributes);
    let conditions = attributes.iter().filter_map(|attribute| {
        let condition = attribute.written.cfg()?;
        // It holds nothing back where it is not there.
        Some(attribute.there.clone().opposite().or(condition))
    });
    conditions.collect()
}

/// The attributes that are there when tests run, at least in some builds.
fn set_in_tests(attributes: &[&Group]) -> Vec<Attribute> {
    let mut set = set(attributes);
    set.retain(|attribute| attribute.there.truth_in_tests() != Some(false));
    set
}

/// The attributes that are there in some build, those that `cfg_attr` sets included.
pub(super) fn set(attributes: &[&Group]) -> Vec<Attribute> {
    let written = attributes.iter().map(|a| a.stream().into_iter().collect());
    let open = written.map(|written| Attribute {
        written: Written(written),
        there: Condition::Is(true),
        under: Vec::new(),
    });
    let mut open: Vec<_> = open.collect();
    let mut set = Vec::new();
    while let Some(attribute) = open.pop() {
        match attribute.set_by_cfg_attr() {
            Some(inner) => open.extend(inner),
            None => set.push(attribute),
        }
    }
    set.retain(|attribute| attribute.there.truth() != Some(false));
    set
}

impl Attribute {
    /// The attributes in `cfg_attr(condition, …)`, if it is one.
    fn set_by_cfg_attr(&self) -> Option<Vec<Self>> {
        let [TokenTree::Ident(name), rest @ ..] = &self.written.0[..] else {
            return None;
        };
        let list = group(rest.first(), Delimiter::Parenthesis).filter(|_| name == "cfg_attr")?;
        let list: Vec<_> = list.stream().into_iter().collect();
        let mut parts = list.split(|token| is_punct(token, ','));
        let of = parts.next()?;
        let there = self.there.clone().and(condition(of));
        let mut under = self.under.clone();
        under.push(of.iter().cloned().collect());
        let attribute = |written: &[TokenTree]| Self {
            written: Written(written.to_vec()),
            there: there.clone(),
            under: under.clone(),
        };
        Some(parts.map(attribute).collect())
    }
}

impl Written {
    /// The names of its path.
    pub(super) fn path(&self) -> Vec<&Ident> {
        let in_path =
            |token: &&TokenTree| matches!(token, TokenTree::Ident(_)) || is_punct(token, ':');
        let path = self.0.iter().take_while(in_path);
        let names = path.filter_map(|token| match token {
            TokenTree::Ident(name) => Some(name),
            _ => None,
        });
        names.collect()
    }

    /// The last name of its path.
    pub(super) fn name(&self) -> String {
        self.path()
            .last()
            .map_or(String::new(), ToString::to_string)
    }

    /// What stands in the brackets behind its path, which can be of any kind.
    pub(super) fn arguments(&self) -> Option<&Group> {
        match self.0.last() {
            Some(TokenTree::Group(arguments)) => Some(arguments),
            _ => None,
        }
    }

    /// Whether it is a `#[case]`, which can have a name of its own behind it: `#[case::empty]`.
    fn is_case(&self) -> bool {
        self.path().iter().any(|name| *name == "case")
    }

    fn is_ignore(&self) -> bool {
        matches!(&self.0[..], [TokenTree::Ident(name), ..] if name == "ignore")
    }

    /// The condition, if it is a `cfg(…)`.
    fn cfg(&self) -> Option<Condition> {
        match &self.0[..] {
            [TokenTree::Ident(name), TokenTree::Group(condition), ..] if name == "cfg" => {
                Some(within(condition))
            }
            _ => None,
        }
    }

    /// The file that it names, if it is a `path = "…"`.
    fn path_named(&self) -> Option<String> {
        match &self.0[..] {
            [TokenTree::Ident(name), _, TokenTree::Literal(path)] if name == "path" => string(path),
            _ => None,
        }
    }
}

/// The files that a `mod name;` can mean, each with when it is meant: those that a `path = "…"` names,
/// which `cfg_attr` can set for one platform each, and `None` for the usual one if there may be no such
/// attribute.
pub(super) fn files_named(attributes: &[&Group]) -> Vec<(Option<String>, Condition)> {
    let set = set_in_tests(attributes);
    let named = set.iter().filter_map(|attribute| {
        let path = attribute.written.path_named()?;
        Some((Some(path), attribute.there.clone()))
    });
    let mut files: Vec<_> = named.collect();
    let named = files.iter().map(|(_, when)| when.clone()).collect();
    let usual = Condition::Any(named).opposite();
    if usual.truth_in_tests() != Some(false) {
        files.push((None, usual));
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
