//! What a name means where it stands, as far as that is one of the things that are known here.

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::{
    Alias, AtomicNodeIndex, Expr, ExprAttribute, ExprContext, ExprName, Identifier,
};
use ruff_text_size::TextRange;

use super::bound::imported;
use super::vocabulary::{listed, root};

/// The modules whose names have a meaning here.
const KNOWN: [&str; 3] = ["pytest", "unittest", "sys"];

/// The names of marks, which count as such from wherever they come: projects hand them on through modules
/// of their own.
const MARKS: [(&str, &str); 7] = [
    ("mark", "pytest"),
    ("skipif", "pytest"),
    ("xfail", "pytest"),
    ("skip", "unittest"),
    ("skipIf", "unittest"),
    ("skipUnless", "unittest"),
    ("expectedFailure", "unittest"),
];

/// What ends the program without an import.
const EXITS: [&str; 2] = ["exit", "quit"];

/// What `from pytest import *` brings that has a meaning.
const ALL_OF_PYTEST: [&str; 7] = [
    "deprecated_call",
    "importorskip",
    "mark",
    "raises",
    "skip",
    "warns",
    "xfail",
];

#[derive(Clone, Debug)]
enum Meaning {
    /// What can stand in its place: `pytest.raises`, or a mark that the file gives a name.
    Is(Expr),
    /// It comes from a module that is not known.
    Foreign,
}

/// The names that mean something at some place. One that is not among them is the file's own.
#[derive(Clone, Debug)]
pub(super) struct Names(BTreeMap<String, Meaning>);

impl Names {
    /// Those that mean something before the file says anything.
    pub(super) fn built_in() -> Self {
        let modules = KNOWN.map(|module| (module.to_owned(), Meaning::Is(name(module))));
        let marks = MARKS.map(|(mark, module)| (mark.to_owned(), is(module, mark)));
        let exits = EXITS.map(|end| (end.to_owned(), is("sys", "exit")));
        Self(modules.into_iter().chain(marks).chain(exits).collect())
    }

    /// Takes the meaning of names that are bound to something else.
    pub(super) fn forget(&mut self, names: &BTreeSet<String>) {
        self.0.retain(|name, _| !names.contains(name));
    }

    /// `import name`, where `import a.b` binds the module `a`, and with a new name the other one.
    pub(super) fn import(&mut self, import: &Alias) {
        let path = if import.asname.is_some() {
            import.name.as_str()
        } else {
            imported(import)
        };
        let mut parts = path.split('.');
        let first = parts.next().filter(|first| KNOWN.contains(first));
        let meaning = first.map(|first| Meaning::Is(parts.fold(name(first), part)));
        let meaning = meaning.unwrap_or(Meaning::Foreign);
        self.0.insert(imported(import).to_owned(), meaning);
    }

    /// `from module import name`
    pub(super) fn import_from(&mut self, module: &str, import: &Alias) {
        let imported_name = import.name.as_str();
        if imported_name != "*" {
            let name = imported(import);
            // From elsewhere it counts as a mark only under the name of one.
            let meaning = meaning_in(module, imported_name).or_else(|| of_mark(name));
            let meaning = meaning.map_or(Meaning::Foreign, Meaning::Is);
            self.0.insert(name.to_owned(), meaning);
        } else if module == "pytest" {
            let all = ALL_OF_PYTEST.map(|one| (one.to_owned(), is("pytest", one)));
            self.0.extend(all);
        }
    }

    /// `expect = pytest.raises`, also several at once. The value is already written by what it means.
    pub(super) fn assign(&mut self, target: &Expr, value: &Expr) {
        match (target, value) {
            (Expr::Tuple(targets), Expr::Tuple(values)) => {
                let both = targets.iter().zip(values);
                both.for_each(|(target, value)| self.assign(target, value));
            }
            (Expr::Name(target), value) => {
                let meaning = Some(value).filter(|value| has_known_meaning(value));
                let meaning = meaning.map(|value| Meaning::Is(value.clone()));
                self.0
                    .extend(meaning.map(|meaning| (target.id.to_string(), meaning)));
            }
            _ => {}
        }
    }

    /// What holds behind code that can have taken either way. A name that has a known meaning on one of
    /// them, as in `try` and not in `except ImportError`, keeps it. If it has one on both, the later counts.
    pub(super) fn or(mut self, other: Self) -> Self {
        for (name, meaning) in other.0 {
            if matches!(meaning, Meaning::Is(_)) || !self.0.contains_key(&name) {
                self.0.insert(name, meaning);
            }
        }
        self
    }

    /// What to write in the place of an expression whose parts are already written so. That has no place in
    /// the file, and needs none: only calls are looked up there, and these stay what they are.
    pub(super) fn written(&self, expression: &Expr) -> Option<Expr> {
        match expression {
            Expr::Name(name) => self.written_name(name),
            Expr::Attribute(one) => self.written_part(one),
            _ => None,
        }
    }

    fn written_name(&self, written: &ExprName) -> Option<Expr> {
        let id = written.id.as_str();
        if written.ctx != ExprContext::Load {
            return None;
        }
        match self.0.get(id) {
            Some(Meaning::Is(meaning)) => Some(meaning.clone()),
            // It must not be taken for the module.
            None if KNOWN.contains(&id) => Some(name(&format!("own {id}"))),
            _ => None,
        }
    }

    /// A mark that a module hands on which is not known.
    fn written_part(&self, written: &ExprAttribute) -> Option<Expr> {
        let first = root(&written.value)?;
        let is_foreign = matches!(self.0.get(first.id.as_str()), Some(Meaning::Foreign));
        of_mark(&written.attr).filter(|_| is_foreign)
    }
}

/// What `from module import one` means, if the module is known.
fn meaning_in(module: &str, one: &str) -> Option<Expr> {
    let mut parts = module.split('.');
    let first = parts.next().filter(|first| KNOWN.contains(first))?;
    Some(part(parts.fold(name(first), part), one))
}

fn of_mark(name: &str) -> Option<Expr> {
    let mut marks = MARKS.iter();
    let (mark, module) = marks.find(|(mark, _)| *mark == name)?;
    Some(part(self::name(module), mark))
}

fn is(module: &str, one: &str) -> Meaning {
    Meaning::Is(part(name(module), one))
}

/// Whether it is something of a known module, or marks of it that are made or listed.
fn has_known_meaning(value: &Expr) -> bool {
    let parts = listed(value).split_first();
    parts.is_some_and(|(first, others)| is_known(first) && others.iter().all(is_known))
}

fn is_known(value: &Expr) -> bool {
    match value {
        Expr::Call(mark) => is_mark(&mark.func),
        other => root(other).is_some_and(|module| KNOWN.contains(&module.id.as_str())),
    }
}

/// Whether it is `pytest.mark.x`, or one of the marks of `unittest`.
fn is_mark(function: &Expr) -> bool {
    let path = path(function);
    let is_one = |(mark, module): &(&str, &str)| path == [*module, *mark];
    path.starts_with(&["pytest", "mark"]) || MARKS.iter().any(is_one)
}

/// The names of `a.b.c`, or none if it is something else.
fn path(mut expression: &Expr) -> Vec<&str> {
    let mut path = Vec::new();
    while let Expr::Attribute(one) = expression {
        path.push(one.attr.as_str());
        expression = &one.value;
    }
    let Expr::Name(first) = expression else {
        return Vec::new();
    };
    path.push(&first.id);
    path.reverse();
    path
}

fn name(id: &str) -> Expr {
    Expr::Name(ExprName {
        node_index: AtomicNodeIndex::NONE,
        range: TextRange::default(),
        id: id.into(),
        ctx: ExprContext::Load,
    })
}

fn part(of: Expr, name: &str) -> Expr {
    Expr::Attribute(ExprAttribute {
        node_index: AtomicNodeIndex::NONE,
        range: TextRange::default(),
        value: Box::new(of),
        attr: Identifier::new(name, TextRange::default()),
        ctx: ExprContext::Load,
    })
}
