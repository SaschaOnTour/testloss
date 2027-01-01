//! Walks through the tokens of a file and notes its functions and the files it takes in.

use proc_macro2::{Delimiter, Group, Ident, LineColumn, Span, TokenStream, TokenTree};

use super::around::Around;
use super::attributes::{Marks, built, files_named, marks, string};
use super::calls::Call;
use super::condition::{Built, arms};
use super::contract::{contract, of_each_method};
use super::files::{self, Module};
use super::items::{Attributed, Item, inner_attributes, items};
use super::owner::{owner, takes_self};
use super::text::{normalised, rows};
use super::tokens::is_punct;
use super::vocabulary::{TEST_PREFIX, Vocabulary, is_idle};
use crate::domain::function::{Assertion, Function, LeftOut, Place, Says};
use crate::domain::reach::Reach;
use crate::domain::source::{Part, Source};

const IN_FUNCTION: &str = "it stands in a function, where no test run looks";

/// All functions of the file, those in macros and in other functions included, and what it takes in.
pub(super) fn source(
    tokens: TokenStream,
    reach: &Reach<LineColumn>,
    file: &str,
    vocabulary: &Vocabulary,
) -> Source {
    let mut walk = Walk {
        file,
        vocabulary,
        reach,
        modules: Vec::new(),
        folders: Vec::new(),
        found: Vec::new(),
        parts: Vec::new(),
    };
    walk.scope(tokens, Around::NOTHING);
    Source {
        file: file.to_owned(),
        functions: walk.found,
        parts: walk.parts,
    }
}

struct Walk<'a> {
    file: &'a str,
    vocabulary: &'a Vocabulary,
    reach: &'a Reach<LineColumn>,
    modules: Vec<String>,
    /// Where the files of these modules stand, each within the one before.
    folders: Vec<String>,
    found: Vec<Function>,
    parts: Vec<Part>,
}

impl Walk<'_> {
    /// A file or a module, which can begin with a `#![cfg(…)]`.
    fn scope(&mut self, tokens: TokenStream, around: Around) {
        let all: Vec<_> = tokens.into_iter().collect();
        let built = around.built.and(built(&inner_attributes(&all)));
        let inside = Around {
            built: &built,
            ..around
        };
        self.items(&all, inside);
    }

    fn stream(&mut self, tokens: TokenStream, around: Around) {
        self.items(&tokens.into_iter().collect::<Vec<_>>(), around);
    }

    fn items(&mut self, tokens: &[TokenTree], around: Around) {
        for item in items(tokens) {
            self.item(&item, around);
        }
    }

    fn item(&mut self, item: &Attributed, around: Around) {
        let built = around.built.and(built(&item.of_statement));
        self.built_item(item, around.only_where(&built));
    }

    fn built_item(&mut self, item: &Attributed, around: Around) {
        let Attributed { above, item, .. } = item;
        match item {
            Item::Function { name, header, body } => {
                self.function(name, body, above, around.at_function(takes_self(header)));
            }
            Item::Signature { name, header } => {
                self.signature(name, above, around.at_function(takes_self(header)));
            }
            Item::Block { header, body } => self.block(&owner(header), body, above, around),
            Item::Module { name, body } => self.module(name, body, above, around),
            Item::File { name } => self.file(name, above, around),
            Item::Macro { path, name, body } => self.macro_call(path, name, body, around),
            Item::Call { name, call } => self.call(name, *call, around),
            Item::Group(group) => self.group(group, around),
        }
    }

    fn file(&mut self, name: &Ident, attributes: &[&Group], around: Around) {
        for (path, when) in files_named(attributes) {
            let module = Module {
                file: self.file,
                folders: &self.folders,
                name: &plain(name),
                path: path.as_deref(),
            };
            let (places, places_from_root) = (module.places(), module.places_from_root());
            self.takes_in(places, places_from_root, &around.built.and([when]));
        }
    }

    fn takes_in(&mut self, places: Vec<String>, places_from_root: Vec<String>, built: &Built) {
        let left_out = LeftOut {
            ignored: built.leaves_out(),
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
        let is_table = !around.in_assertion && self.is_reached(list.span_open(), around);
        let function = self.current(around).filter(|_| is_table);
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

    /// An `impl` or a `trait`.
    fn block(&mut self, owner: &str, body: &Group, attributes: &[&Group], around: Around) {
        let inside = Around {
            invariants: &of_each_method(attributes),
            ..around
        };
        self.modules.push(owner.to_owned());
        self.scope(body.stream(), inside);
        self.modules.pop();
    }

    fn function(&mut self, name: &Ident, body: &Group, attributes: &[&Group], around: Around) {
        let function = self.described(name, body.stream(), attributes, around);
        let inside = around.in_function(self.found.len());
        self.found.push(function);
        self.stream(body.stream(), inside);
    }

    /// One without a body can still promise something. Nothing runs there, so it is no test by any name.
    fn signature(&mut self, name: &Ident, attributes: &[&Group], around: Around) {
        let function = self.described(name, TokenStream::new(), attributes, around);
        self.found.push(Function {
            is_test: false,
            ..function
        });
    }

    fn described(
        &self,
        name: &Ident,
        body: TokenStream,
        attributes: &[&Group],
        around: Around,
    ) -> Function {
        let marks = marks(attributes, self.vocabulary);
        let line = name.span().start().line;
        let name = plain(name);
        Function {
            is_test: is_test(&marks, around, &name),
            has_test_attribute: marks.is_test,
            ignored: around.built.and([marks.runs.clone()]).leaves_out(),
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
            body: normalised(body),
            contract: contract(attributes, around.invariants),
            name,
            ..Function::default()
        }
    }

    fn macro_call(&mut self, path: &[TokenTree], name: &Ident, body: &Group, around: Around) {
        let (at, name) = (name.span(), plain(name));
        if name == "stringify" {
            return;
        }
        let path = normalised(path.iter().cloned().collect());
        let text = || format!("{path}{name}({})", normalised(body.stream()));
        let own = Around {
            is_unreached: around.is_unreached || is_idle(&name, body),
            ..around
        };
        let says = Vocabulary::macro_says(&name, body);
        self.assertion((&name, at), text, says, own);
        if name == "vec" {
            self.table(body, around);
        }
        let inside = Around {
            in_proptest: around.in_proptest || name == "proptest",
            in_assertion: around.in_assertion || self.vocabulary.is_assertion(&name),
            ..around
        };
        self.within_macro(&name, body, inside);
    }

    fn within_macro(&mut self, name: &str, body: &Group, around: Around) {
        let tokens: Vec<_> = body.stream().into_iter().collect();
        match name {
            "include" => self.include(&tokens, around),
            "cfg_if" => self.cfg_if(&tokens, around),
            _ => self.items(&tokens, around),
        }
    }

    /// Each branch of a `cfg_if!` is built under a condition of its own.
    fn cfg_if(&mut self, tokens: &[TokenTree], around: Around) {
        let arms = arms(tokens);
        for (condition, block) in arms.iter().flatten() {
            let built = around.built.and([condition.clone()]);
            self.stream(block.stream(), around.only_where(&built));
        }
        if arms.is_none() {
            self.items(tokens, around);
        }
    }

    fn call(&mut self, name: &Ident, Call { on, named }: Call, around: Around) {
        let (at, name) = (name.span(), plain(name));
        let text = || normalised(on.iter().chain(named).cloned().collect());
        self.assertion((&name, at), text, Says::WhatAHelperChecks, around);
        let is_reached = self.is_reached(at, around);
        let function = self.current(around).filter(|_| is_reached);
        function.map(|function| function.calls.insert(name));
    }

    /// `include!("file.rs")`
    fn include(&mut self, arguments: &[TokenTree], around: Around) {
        if let [TokenTree::Literal(path), behind @ ..] = arguments
            && behind.iter().all(|token| is_punct(token, ','))
        {
            let path = string(path).map(|path| files::beside(self.file, &path));
            let places: Vec<_> = path.into_iter().collect();
            self.takes_in(places.clone(), places, around.built);
        }
    }

    /// Notes what stands there as `text` if its name is that of an assertion.
    fn assertion(
        &mut self,
        (name, at): (&str, Span),
        text: impl Fn() -> String,
        says: Says,
        around: Around,
    ) {
        let is_assertion = self.vocabulary.is_assertion(name);
        let is_reached = is_assertion && self.is_reached(at, around);
        let function = self.current(around).filter(|_| is_assertion);
        let Some(function) = function else { return };
        if is_reached {
            function.assertions.push(Assertion { text: text(), says });
        } else {
            function.idle += 1;
        }
    }

    fn is_reached(&self, at: Span, around: Around) -> bool {
        !around.is_unreached && self.reach.gets_to(at.start())
    }

    fn current(&mut self, around: Around) -> Option<&mut Function> {
        self.found.get_mut(around.function?)
    }
}

/// A test by its attribute, by its place, or by its name as members of shared suites are.
fn is_test(marks: &Marks, around: Around, name: &str) -> bool {
    marks.is_test || around.in_proptest || name.starts_with(TEST_PREFIX)
}

/// The name without the `r#` of a raw one.
fn plain(name: &Ident) -> String {
    let name = name.to_string();
    name.strip_prefix("r#").map_or(name.clone(), str::to_owned)
}
