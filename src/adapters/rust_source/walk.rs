//! Walks through the tokens of a file and notes its functions.

use proc_macro2::{Delimiter, Group, Ident, TokenStream};

use super::attributes::{Marks, marks};
use super::items::{Attributed, Item, items};
use super::text::{normalised, rows};
use super::vocabulary::{TEST_PREFIX, Vocabulary};
use crate::domain::function::{Assertion, Function, Place, Says};

/// All functions of the file, those in macros and in other functions included.
pub(super) fn functions(tokens: TokenStream, file: &str, vocabulary: &Vocabulary) -> Vec<Function> {
    let mut walk = Walk {
        file,
        vocabulary,
        modules: Vec::new(),
        found: Vec::new(),
    };
    walk.stream(tokens, Around::default());
    walk.found
}

/// What the tokens at hand stand in.
#[derive(Clone, Copy, Default)]
struct Around {
    /// The innermost function, as an index into the found ones.
    function: Option<usize>,
    /// In `proptest!` and in no function there, so that a function is a test.
    in_proptest: bool,
    /// In the arguments of an assertion macro, where a list is a value and no table of cases.
    in_assertion: bool,
}

struct Walk<'a> {
    file: &'a str,
    vocabulary: &'a Vocabulary,
    modules: Vec<String>,
    found: Vec<Function>,
}

impl Walk<'_> {
    fn stream(&mut self, tokens: TokenStream, around: Around) {
        let tokens: Vec<_> = tokens.into_iter().collect();
        for item in items(&tokens) {
            self.item(&item, around);
        }
    }

    fn item(&mut self, Attributed { attributes, item }: &Attributed, around: Around) {
        match item {
            Item::Function { name, body } => self.function(name, body, attributes, around),
            Item::Module { name, body } => self.module(name, body, around),
            Item::Macro { name, body } => self.macro_call(&plain(name), body, around),
            Item::Call { name, arguments } => self.call(plain(name), arguments, around),
            Item::Group(group) => self.group(group, around),
        }
    }

    fn group(&mut self, group: &Group, around: Around) {
        if group.delimiter() == Delimiter::Bracket {
            self.table(group, around);
        }
        self.stream(group.stream(), around);
    }

    fn table(&mut self, list: &Group, around: Around) {
        let function = self.current(around).filter(|_| !around.in_assertion);
        if let Some(function) = function {
            function.tables.push(rows(list));
        }
    }

    fn module(&mut self, name: &Ident, body: &Group, around: Around) {
        self.modules.push(plain(name));
        self.stream(body.stream(), around);
        self.modules.pop();
    }

    fn function(&mut self, name: &Ident, body: &Group, attributes: &[&Group], around: Around) {
        let function = self.described(name, body, attributes, around);
        let inside = Around {
            function: Some(self.found.len()),
            ..Around::default()
        };
        self.found.push(function);
        self.stream(body.stream(), inside);
    }

    fn described(
        &self,
        name: &Ident,
        body: &Group,
        attributes: &[&Group],
        around: Around,
    ) -> Function {
        let marks = marks(attributes, self.vocabulary);
        let line = name.span().start().line;
        let name = plain(name);
        Function {
            is_test: is_test(marks, around, &name),
            has_test_attribute: marks.is_test,
            ignored: marks.ignored,
            should_panic: marks.should_panic,
            place: Place {
                file: self.file.to_owned(),
                line,
            },
            modules: self.modules.clone(),
            cases: marks.cases,
            body: normalised(body.stream()),
            name,
            ..Function::default()
        }
    }

    fn macro_call(&mut self, name: &str, body: &Group, around: Around) {
        let says = Vocabulary::macro_says(name, body);
        self.assertion(name, body, says, around);
        if name == "vec" {
            self.table(body, around);
        }
        let inside = Around {
            in_proptest: around.in_proptest || name == "proptest",
            in_assertion: around.in_assertion || self.vocabulary.is_assertion(name),
            ..around
        };
        self.stream(body.stream(), inside);
    }

    fn call(&mut self, name: String, arguments: &Group, around: Around) {
        self.assertion(&name, arguments, Says::WhatAHelperChecks, around);
        let function = self.current(around);
        function.map(|function| function.calls.insert(name));
    }

    /// Notes `name` with its arguments if it is the name of an assertion.
    fn assertion(&mut self, name: &str, arguments: &Group, says: Says, around: Around) {
        let is_assertion = self.vocabulary.is_assertion(name);
        let function = self.current(around).filter(|_| is_assertion);
        if let Some(function) = function {
            function.assertions.push(Assertion {
                text: format!("{name}({})", normalised(arguments.stream())),
                says,
            });
        }
    }

    fn current(&mut self, around: Around) -> Option<&mut Function> {
        self.found.get_mut(around.function?)
    }
}

/// A test by its attribute, by its place, or by its name as members of shared suites are.
fn is_test(marks: Marks, around: Around, name: &str) -> bool {
    marks.is_test || around.in_proptest || name.starts_with(TEST_PREFIX)
}

/// The name without the `r#` of a raw one.
fn plain(name: &Ident) -> String {
    let name = name.to_string();
    name.strip_prefix("r#").map_or(name.clone(), str::to_owned)
}
