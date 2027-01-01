//! Walks through the tokens of a file and notes its functions and the files it takes in.

use proc_macro2::{Delimiter, Group, Ident, TokenStream, TokenTree};

use super::attributes::{Marks, files_named, marks, string};
use super::calls::Call;
use super::files::{self, Module};
use super::flow;
use super::items::{Attributed, Item, inner_attributes, items};
use super::text::{normalised, rows};
use super::vocabulary::{TEST_PREFIX, Vocabulary, is_idle};
use crate::domain::function::{Assertion, Function, Ignored, LeftOut, Place, Says};
use crate::domain::source::{Part, Source};

const IN_FUNCTION: &str = "it stands in a function, where no test run looks";

/// All functions of the file, those in macros and in other functions included, and what it takes in.
pub(super) fn source(tokens: TokenStream, file: &str, vocabulary: &Vocabulary) -> Source {
    let mut walk = Walk {
        file,
        vocabulary,
        modules: Vec::new(),
        folders: Vec::new(),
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
    /// Where the files of these modules stand, each within the one before.
    folders: Vec<String>,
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
        let (reached, behind) = flow::split_at_end(&tokens);
        self.items(reached, around);
        self.items(behind, unreached(around));
    }

    fn items(&mut self, tokens: &[TokenTree], around: Around) {
        for item in items(tokens) {
            self.item(&item, around);
        }
    }

    fn item(&mut self, Attributed { attributes, item }: &Attributed, around: Around) {
        let under = self.under(attributes, around);
        match item {
            Item::Function { name, body } => self.function(name, body, attributes, around),
            Item::Module { name, body } => self.module(name, body, attributes, under),
            Item::File { name } => self.file(name, attributes, under),
            Item::Macro { name, body } => self.macro_call(&plain(name), body, under),
            Item::Call { name, call } => self.call(plain(name), *call, under),
            Item::LeftOut((group, ignored)) => self.left_out(group, *ignored, under),
            Item::Group(group) => self.group(group, under),
        }
    }

    /// What stands under the attributes too. An assertion that is never built is never reached.
    fn under(&self, attributes: &[&Group], around: Around) -> Around {
        let own = marks(attributes, self.vocabulary).ignored;
        Around {
            ignored: around.ignored.max(own),
            is_unreached: around.is_unreached || own == Ignored::Always,
            ..around
        }
    }

    fn left_out(&mut self, block: &Group, ignored: Ignored, around: Around) {
        let inside = Around {
            ignored: around.ignored.max(ignored),
            is_unreached: around.is_unreached || ignored == Ignored::Always,
            ..around
        };
        self.stream(block.stream(), inside);
    }

    fn file(&mut self, name: &Ident, attributes: &[&Group], around: Around) {
        for (path, ignored) in files_named(attributes) {
            let module = Module {
                file: self.file,
                folders: &self.folders,
                name: &plain(name),
                path: path.as_deref(),
            };
            let (places, places_from_root) = (module.places(), module.places_from_root());
            self.takes_in(places, places_from_root, around.ignored.max(ignored));
        }
    }

    fn takes_in(&mut self, places: Vec<String>, places_from_root: Vec<String>, ignored: Ignored) {
        let left_out = LeftOut {
            ignored,
            because: format!("a `cfg` in {} covers its `mod`", self.file),
        };
        self.parts.push(Part {
            places,
            places_from_root,
            left_out,
        });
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

    fn module(&mut self, name: &Ident, body: &Group, attributes: &[&Group], around: Around) {
        let named = files_named(attributes).into_iter().next();
        let folder = named.and_then(|(path, _)| path);
        self.folders.push(folder.unwrap_or_else(|| plain(name)));
        self.modules.push(plain(name));
        self.scope(body.stream(), around);
        self.modules.pop();
        self.folders.pop();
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
            left_out: around
                .function
                .map_or_else(LeftOut::default, |_| LeftOut::always(IN_FUNCTION)),
            modules: self.modules.clone(),
            cases: marks.cases,
            body: normalised(body.stream()),
            name,
            ..Function::default()
        }
    }

    fn macro_call(&mut self, name: &str, body: &Group, around: Around) {
        if name == "stringify" {
            return;
        }
        let says = Vocabulary::macro_says(name, body);
        let own = Around {
            is_unreached: around.is_unreached || is_idle(name, body),
            ..around
        };
        let text = || format!("{name}({})", normalised(body.stream()));
        self.assertion(name, text, says, own);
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

    fn call(&mut self, name: String, Call { on, named }: Call, around: Around) {
        let text = || normalised(on.iter().chain(named).cloned().collect());
        self.assertion(&name, text, Says::WhatAHelperChecks, around);
        let function = self.current(around).filter(|_| !around.is_unreached);
        function.map(|function| function.calls.insert(name));
    }

    /// `include!("file.rs")`
    fn include(&mut self, name: &str, arguments: &Group, around: Around) {
        let arguments: Vec<_> = arguments.stream().into_iter().collect();
        if let ("include", [TokenTree::Literal(path)]) = (name, &arguments[..]) {
            let path = string(path).map(|path| files::beside(self.file, &path));
            let places: Vec<_> = path.into_iter().collect();
            self.takes_in(places.clone(), places, around.ignored);
        }
    }

    /// Notes what stands there as `text` if `name` is the name of an assertion.
    fn assertion(&mut self, name: &str, text: impl Fn() -> String, says: Says, around: Around) {
        let is_assertion = self.vocabulary.is_assertion(name);
        let function = self.current(around).filter(|_| is_assertion);
        let Some(function) = function else { return };
        if around.is_unreached {
            function.idle += 1;
        } else {
            function.assertions.push(Assertion { text: text(), says });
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
