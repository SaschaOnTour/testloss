//! Walks through the tokens of a file and notes its functions and the files it takes in.

use proc_macro2::{Delimiter, Group, Ident, TokenStream, TokenTree};

use super::attributes::{Marks, file_named, marks, string};
use super::items::{Attributed, Item, inner_attributes, items};
use super::text::{normalised, rows};
use super::vocabulary::{TEST_PREFIX, Vocabulary, is_idle};
use super::{files, flow};
use crate::domain::function::{Assertion, Function, Ignored, LeftOut, Place, Says};
use crate::domain::source::{Part, Source};

/// All functions of the file, those in macros and in other functions included, and what it takes in.
pub(super) fn source(tokens: TokenStream, file: &str, vocabulary: &Vocabulary) -> Source {
    let mut walk = Walk {
        file,
        vocabulary,
        modules: Vec::new(),
        found: Vec::new(),
        parts: Vec::new(),
    };
    walk.scope(tokens, Around::default());
    Source {
        file: file.to_owned(),
        functions: walk.found,
        parts: walk.parts,
    }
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
    /// Where the function never gets.
    is_unreached: bool,
    /// How far the modules around and the file are switched off.
    ignored: Ignored,
}

struct Walk<'a> {
    file: &'a str,
    vocabulary: &'a Vocabulary,
    modules: Vec<String>,
    found: Vec<Function>,
    parts: Vec<Part>,
}

impl Walk<'_> {
    /// A file or a module, which can begin with a `#![cfg(…)]`.
    fn scope(&mut self, tokens: TokenStream, around: Around) {
        let all: Vec<_> = tokens.clone().into_iter().collect();
        let own = marks(&inner_attributes(&all), self.vocabulary).ignored;
        let around = Around {
            ignored: around.ignored.max(own),
            ..around
        };
        self.stream(tokens, around);
    }

    fn stream(&mut self, tokens: TokenStream, around: Around) {
        let tokens: Vec<_> = tokens.into_iter().collect();
        let (reached, behind) = tokens.split_at(flow::reached(&tokens));
        self.items(reached, around);
        self.items(behind, unreached(around));
    }

    fn items(&mut self, tokens: &[TokenTree], around: Around) {
        for item in items(tokens) {
            self.item(&item, around);
        }
    }

    fn item(&mut self, Attributed { attributes, item }: &Attributed, around: Around) {
        match item {
            Item::Function { name, body } => self.function(name, body, attributes, around),
            Item::Module { name, body } => self.module(name, body, self.under(attributes, around)),
            Item::File { name } => self.file(name, attributes, around),
            Item::Macro { name, body } => self.macro_call(&plain(name), body, around),
            Item::Call { name, arguments } => self.call(plain(name), arguments, around),
            Item::NeverRun(group) => self.stream(group.stream(), unreached(around)),
            Item::Group(group) => self.group(group, around),
        }
    }

    /// What stands under the attributes too.
    fn under(&self, attributes: &[&Group], around: Around) -> Around {
        let own = marks(attributes, self.vocabulary).ignored;
        Around {
            ignored: around.ignored.max(own),
            ..around
        }
    }

    fn file(&mut self, name: &Ident, attributes: &[&Group], around: Around) {
        let path = file_named(attributes);
        let places = files::of_module(self.file, &self.modules, &plain(name), path.as_deref());
        self.takes_in(places, self.under(attributes, around));
    }

    fn takes_in(&mut self, places: Vec<String>, around: Around) {
        let left_out = LeftOut {
            ignored: around.ignored,
            because: format!("a `cfg` in {} covers its `mod`", self.file),
        };
        self.parts.push(Part { places, left_out });
    }

    fn group(&mut self, group: &Group, around: Around) {
        if group.delimiter() == Delimiter::Bracket {
            self.table(group, around);
        }
        self.stream(group.stream(), around);
    }

    fn table(&mut self, list: &Group, around: Around) {
        let function = self
            .current(around)
            .filter(|_| !around.in_assertion && !around.is_unreached);
        if let Some(function) = function {
            function.tables.push(rows(list));
        }
    }

    fn module(&mut self, name: &Ident, body: &Group, around: Around) {
        self.modules.push(plain(name));
        self.scope(body.stream(), around);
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
            ignored: marks.ignored.max(around.ignored),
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
        let own = Around {
            is_unreached: around.is_unreached || is_idle(name, body),
            ..around
        };
        self.assertion(name, body, says, own);
        self.include(name, body, around);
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
        let function = self.current(around).filter(|_| !around.is_unreached);
        function.map(|function| function.calls.insert(name));
    }

    /// `include!("file.rs")`
    fn include(&mut self, name: &str, arguments: &Group, around: Around) {
        let arguments: Vec<_> = arguments.stream().into_iter().collect();
        if let ("include", [TokenTree::Literal(path)]) = (name, &arguments[..]) {
            let path = string(path).map(|path| files::beside(self.file, &path));
            self.takes_in(path.into_iter().collect(), around);
        }
    }

    /// Notes `name` with its arguments if it is the name of an assertion.
    fn assertion(&mut self, name: &str, arguments: &Group, says: Says, around: Around) {
        let is_assertion = self.vocabulary.is_assertion(name);
        let function = self.current(around).filter(|_| is_assertion);
        let Some(function) = function else { return };
        if around.is_unreached {
            function.idle += 1;
        } else {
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

fn unreached(around: Around) -> Around {
    Around {
        is_unreached: true,
        ..around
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
