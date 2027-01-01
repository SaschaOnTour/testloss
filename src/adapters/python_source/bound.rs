//! Which names a scope gives a meaning to: `from unittest import skip as disabled`.

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::visitor::{Visitor, walk_except_handler, walk_expr, walk_pattern, walk_stmt};
use ruff_python_ast::{Alias, ExceptHandler, Expr, Identifier, Pattern, Stmt, StmtFunctionDef};

/// The modules whose names have a meaning here.
const KNOWN: [&str; 3] = ["pytest", "unittest", "sys"];

/// What `from pytest import *` or that of another module may bring that has one.
const FROM_ALL: [&str; 7] = [
    "deprecated_call",
    "importorskip",
    "mark",
    "raises",
    "skip",
    "warns",
    "xfail",
];

/// A known module, and the name in it if it is not the module itself.
pub(super) type Meaning = (String, Option<String>);

/// What a file or a function binds, without what the functions and classes in it do.
#[derive(Default)]
pub(super) struct Bound {
    known: BTreeMap<String, Meaning>,
    own: BTreeSet<String>,
}

impl Bound {
    pub(super) fn by(body: &[Stmt]) -> Self {
        let mut bound = Self::default();
        bound.visit_body(body);
        bound
    }

    pub(super) fn by_function(function: &StmtFunctionDef) -> Self {
        let mut bound = Self::by(&function.body);
        for parameter in &*function.parameters {
            bound.own(parameter.name());
        }
        bound
    }

    /// The meanings in this scope, if the ones `around` it have those. A name that has a known meaning
    /// and another one, as after `except ImportError`, keeps the known one.
    pub(super) fn within(self, around: &BTreeMap<String, Meaning>) -> BTreeMap<String, Meaning> {
        let mut meanings = around.clone();
        meanings.retain(|name, _| !self.own.contains(name));
        meanings.extend(self.known);
        meanings
    }

    fn own(&mut self, name: &str) {
        self.own.insert(name.to_owned());
    }

    fn note(&mut self, name: &str, module: &str, part: Option<&str>) {
        if KNOWN.contains(&module) {
            let meaning = (module.to_owned(), part.map(str::to_owned));
            self.known.insert(name.to_owned(), meaning);
        } else {
            self.own(name);
        }
    }

    fn part(&mut self, module: &str, import: &Alias) {
        if import.name.as_str() == "*" {
            for name in FROM_ALL {
                self.note(name, module, Some(name));
            }
        } else {
            self.note(new_name(import), module, Some(&import.name));
        }
    }

    /// `expect = pytest.raises`, also several at once.
    fn assigned(&mut self, target: &Expr, value: &Expr) {
        match (target, value) {
            (Expr::Tuple(targets), Expr::Tuple(values)) => {
                let both = targets.iter().zip(values);
                both.for_each(|(target, value)| self.assigned(target, value));
            }
            (Expr::Name(name), Expr::Attribute(part)) => {
                let module = part
                    .value
                    .as_name_expr()
                    .map_or("", |module| module.id.as_str());
                self.note(&name.id, module, Some(&part.attr));
            }
            _ => {}
        }
    }
}

fn new_name(import: &Alias) -> &str {
    import.asname.as_ref().unwrap_or(&import.name)
}

impl<'a> Visitor<'a> for Bound {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::FunctionDef(function) => self.own(&function.name),
            Stmt::ClassDef(class) => self.own(&class.name),
            Stmt::Import(import) => import.names.iter().for_each(|one| {
                self.note(new_name(one), &one.name, None);
            }),
            Stmt::ImportFrom(import) => {
                let module = import.module.as_ref().map_or("", Identifier::as_str);
                import.names.iter().for_each(|name| self.part(module, name));
            }
            other => {
                if let Stmt::Assign(one) = other {
                    let targets = one.targets.iter();
                    targets.for_each(|target| self.assigned(target, &one.value));
                }
                walk_stmt(self, other);
            }
        }
    }

    fn visit_expr(&mut self, expression: &'a Expr) {
        match expression {
            Expr::Name(name) if !name.ctx.is_load() => self.own(&name.id),
            // They have scopes of their own.
            Expr::Lambda(_)
            | Expr::ListComp(_)
            | Expr::SetComp(_)
            | Expr::DictComp(_)
            | Expr::Generator(_) => {}
            other => walk_expr(self, other),
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(one) = handler;
        one.name.iter().for_each(|name| self.own(name));
        walk_except_handler(self, handler);
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        let name = match pattern {
            Pattern::MatchAs(one) => one.name.as_ref(),
            Pattern::MatchStar(one) => one.name.as_ref(),
            Pattern::MatchMapping(one) => one.rest(),
            _ => None,
        };
        if let Some(name) = name {
            self.own(name);
        }
        walk_pattern(self, pattern);
    }
}
