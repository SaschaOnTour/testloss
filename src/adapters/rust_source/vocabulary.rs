//! Which attributes and names make a test, and which macros and functions assert.

use proc_macro2::{Group, TokenTree};

use super::items::is_punct;
use crate::domain::function::Says;

const TEST_ATTRIBUTES: [&str; 3] = ["test", "wasm_bindgen_test", "rstest"];
/// What the name of a test without an attribute begins with.
pub(super) const TEST_PREFIX: &str = "test_";
/// As names these are the macros that hold no value against another.
const ASSERTION_PREFIXES: [&str; 3] = ["assert", "debug_assert", "prop_assert"];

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

    /// What an assertion macro says. `assert_eq!(x, true)` says no more than `assert!(x)`.
    pub(super) fn macro_says(name: &str, arguments: &Group) -> Says {
        if ASSERTION_PREFIXES.contains(&name) || has_bool_argument(arguments) {
            Says::ThatAConditionHolds
        } else {
            Says::WhatAValueIs
        }
    }
}

/// Whether an assertion macro compares nothing but constants. One about `false` checks something: that
/// it is never reached.
pub(super) fn is_idle(name: &str, arguments: &Group) -> bool {
    let compared = if ASSERTION_PREFIXES.contains(&name) {
        1
    } else if name.ends_with("_eq") || name.ends_with("_ne") {
        2
    } else {
        return false;
    };
    let tokens: Vec<_> = arguments.stream().into_iter().collect();
    let mut compared = tokens.split(|token| is_punct(token, ',')).take(compared);
    compared.all(is_constant)
}

fn is_constant(argument: &[TokenTree]) -> bool {
    argument.iter().all(|token| match token {
        TokenTree::Ident(word) => word == "true",
        TokenTree::Literal(_) | TokenTree::Punct(_) => true,
        TokenTree::Group(_) => false,
    })
}

fn has_bool_argument(arguments: &Group) -> bool {
    let tokens: Vec<_> = arguments.stream().into_iter().collect();
    let mut arguments = tokens.split(|token| is_punct(token, ','));
    arguments.any(|argument| match argument {
        [TokenTree::Ident(value)] => value == "true" || value == "false",
        _ => false,
    })
}
