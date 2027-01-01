//! Which attributes and names make a test, and which macros and functions assert.

use proc_macro2::{Group, TokenTree};

use super::flow::truth;
use super::tokens::is_punct;
use crate::domain::choice::Ways;
use crate::domain::function::Says;

const TEST_ATTRIBUTES: [&str; 3] = ["test", "wasm_bindgen_test", "rstest"];
/// What the name of a test without an attribute begins with.
pub(super) const TEST_PREFIX: &str = "test_";
/// As names these are the macros that hold no value against another.
const ASSERTION_PREFIXES: [&str; 3] = ["assert", "debug_assert", "prop_assert"];

/// The macros of the standard library that never come back.
const PANICS: [&str; 4] = ["panic", "todo", "unimplemented", "unreachable"];
/// Those after which the code goes on in any case, beside the ones that assert.
const GOES_ON: [&str; 11] = [
    "dbg",
    "eprint",
    "eprintln",
    "format",
    "matches",
    "print",
    "println",
    "thread_local",
    "vec",
    "write",
    "writeln",
];

/// The names the project adds to the known ones.
#[derive(Debug, Default)]
pub(crate) struct Vocabulary {
    pub(crate) test_attributes: Vec<String>,
    pub(crate) assertions: Vec<String>,
}

impl Vocabulary {
    /// Whether an attribute whose path ends in `name` makes a function a test.
    pub(super) fn is_test_attribute(&self, name: &str) -> bool {
        TEST_ATTRIBUTES.contains(&name) || self.test_attributes.iter().any(|a| a == name)
    }

    /// Whether the macro, function or method `name` asserts something.
    pub(super) fn is_assertion(&self, name: &str) -> bool {
        ASSERTION_PREFIXES.iter().any(|p| name.starts_with(p))
            || self.assertions.iter().any(|a| a == name)
    }

    /// What an assertion macro says. `assert_eq!(x, true)` says no more than `assert!(x)`, and `assert_ne!`
    /// leaves open what the value is.
    pub(super) fn macro_says(name: &str, arguments: &Group) -> Says {
        if ASSERTION_PREFIXES.contains(&name)
            || name.ends_with("_ne")
            || has_bool_argument(name, arguments)
        {
            Says::ThatAConditionHolds
        } else {
            Says::WhatAValueIs
        }
    }
}

/// How a macro ends, as far as its name says it. One that is not known can hold a `break` that is not
/// seen.
pub(super) fn end_of_macro(name: &str) -> Ways {
    let asserts = ASSERTION_PREFIXES.iter().any(|p| name.starts_with(p));
    if PANICS.contains(&name) {
        Ways::LEAVES
    } else if asserts || GOES_ON.contains(&name) {
        Ways::ANY
    } else {
        Ways::ANY.or_those_of(Ways::BREAKS)
    }
}

/// Whether an assertion macro holds whatever the code does. One that never holds checks something:
/// that it is not reached.
pub(super) fn is_idle(name: &str, arguments: &Group) -> bool {
    let Some(compared) = compared(name) else {
        return false;
    };
    let tokens: Vec<_> = arguments.stream().into_iter().collect();
    let mut arguments = tokens.split(|token| is_punct(token, ',')).take(compared);
    let truth = truth(first(&tokens)).filter(|_| compared == 1);
    truth.unwrap_or_else(|| arguments.all(is_constant))
}

/// How many arguments a known macro holds the code to. What follows them is the message. What a macro
/// of the project does with its own is not known.
fn compared(name: &str) -> Option<usize> {
    let is_one_with = |ending: &str| {
        let beginning = name.strip_suffix(ending);
        beginning.is_some_and(|beginning| ASSERTION_PREFIXES.contains(&beginning))
    };
    if is_one_with("") {
        Some(1)
    } else {
        (is_one_with("_eq") || is_one_with("_ne")).then_some(2)
    }
}

/// The first argument.
fn first(tokens: &[TokenTree]) -> &[TokenTree] {
    let mut arguments = tokens.split(|token| is_punct(token, ','));
    arguments.next().unwrap_or_default()
}

fn is_constant(argument: &[TokenTree]) -> bool {
    argument.iter().all(|token| match token {
        TokenTree::Ident(word) => word == "true" || word == "false",
        TokenTree::Literal(_) | TokenTree::Punct(_) => true,
        TokenTree::Group(group) => is_constant(&group.stream().into_iter().collect::<Vec<_>>()),
    })
}

fn has_bool_argument(name: &str, arguments: &Group) -> bool {
    let tokens: Vec<_> = arguments.stream().into_iter().collect();
    let arguments = tokens.split(|token| is_punct(token, ','));
    let mut compared = arguments.take(compared(name).unwrap_or(usize::MAX));
    compared.any(|argument| match argument {
        [TokenTree::Ident(value)] => value == "true" || value == "false",
        _ => false,
    })
}
