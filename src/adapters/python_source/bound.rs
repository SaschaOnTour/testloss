//! Which names a piece of code binds in its own scope, whatever they mean there.

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::visitor::{Visitor, walk_except_handler, walk_expr, walk_pattern, walk_stmt};
use ruff_python_ast::{
    Alias, ExceptHandler, Expr, ExprLambda, Identifier, Pattern, Stmt, StmtFunctionDef,
};

use super::flow::blocks;
use crate::domain::function::{Ignored, LeftOut};

/// Names that are bound, without those that the functions and classes in the code bind for themselves.
#[derive(Default)]
pub(super) struct Bound {
    names: BTreeSet<String>,
    /// Those that stand for the ones outside: `global x`
    outside: BTreeSet<String>,
}

impl Bound {
    pub(super) fn by(read: impl FnOnce(&mut Self)) -> BTreeSet<String> {
        let mut bound = Self::default();
        read(&mut bound);
        let Self { names, outside } = bound;
        names.difference(&outside).cloned().collect()
    }

    pub(super) fn by_function(function: &StmtFunctionDef) -> BTreeSet<String> {
        Self::by(|bound| {
            bound.visit_body(&function.body);
            for parameter in &*function.parameters {
                bound.note(parameter.name());
            }
        })
    }

    pub(super) fn by_lambda(lambda: &ExprLambda) -> BTreeSet<String> {
        Self::by(|bound| {
            for parameter in lambda.parameters.iter().flat_map(|all| &**all) {
                bound.note(parameter.name());
            }
        })
    }

    fn note(&mut self, name: &str) {
        self.names.insert(name.to_owned());
    }
}

/// The name that an import binds: `import a.b` binds `a`.
pub(super) fn imported(import: &Alias) -> &str {
    let first = || import.name.split('.').next().unwrap_or_default();
    import
        .asname
        .as_ref()
        .map_or_else(first, Identifier::as_str)
}

impl<'a> Visitor<'a> for Bound {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::FunctionDef(function) => self.note(&function.name),
            Stmt::ClassDef(class) => self.note(&class.name),
            Stmt::Import(import) => import.names.iter().for_each(|one| self.note(imported(one))),
            Stmt::ImportFrom(import) => {
                import.names.iter().for_each(|one| self.note(imported(one)));
            }
            Stmt::Global(one) => self
                .outside
                .extend(one.names.iter().map(ToString::to_string)),
            Stmt::Nonlocal(one) => self
                .outside
                .extend(one.names.iter().map(ToString::to_string)),
            other => walk_stmt(self, other),
        }
    }

    fn visit_expr(&mut self, expression: &'a Expr) {
        match expression {
            Expr::Name(name) if !name.ctx.is_load() => self.note(&name.id),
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
        one.name.iter().for_each(|name| self.note(name));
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
            self.note(name);
        }
        walk_pattern(self, pattern);
    }
}

const TAKEN: &str = "something else of the same name follows and takes its place";

/// For each statement that defines a name how far something behind it in the block takes that name.
pub(super) fn replaced(block: &[Stmt]) -> Vec<LeftOut> {
    let mut later = Taken::new();
    let from_the_end = block.iter().rev().map(|statement| {
        let taken = defined(statement).and_then(|name| later.get(name));
        let taken = LeftOut {
            ignored: taken.copied().unwrap_or_default(),
            because: TAKEN.to_owned(),
        };
        for (name, own) in taken_by(statement) {
            let known = later.entry(name).or_default();
            *known = own.max(*known);
        }
        taken
    });
    let mut replaced: Vec<_> = from_the_end.collect();
    replaced.reverse();
    replaced
}

/// The names that have a meaning at the end of the block by what stands in it.
pub(super) fn meant(block: &[Stmt]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for statement in block {
        let bound = taken_by(statement).into_iter();
        if statement.is_delete_stmt() {
            bound.for_each(|(name, _)| {
                names.remove(&name);
            });
        } else {
            let bound = bound.filter(|(name, own)| {
                *own != Ignored::Never || defined(statement) == Some(name.as_str())
            });
            names.extend(bound.map(|(name, _)| name));
        }
    }
    names
}

/// Names, and how far each of them is given to something else.
type Taken = BTreeMap<String, Ignored>;

/// What the statement does to the names it binds, those in its blocks as far as these run.
fn taken_by(statement: &Stmt) -> Taken {
    let blocks = blocks(statement);
    let is_simple = blocks.is_empty();
    let names = Bound::by(|bound| bound.visit_stmt(statement));
    let in_blocks = blocks.iter().flat_map(|(block, left_out)| {
        let names = block.iter().flat_map(taken_by);
        // One that is never taken binds nothing, and one that some runs take does so in these.
        names.map(move |(name, own)| {
            let own = match left_out {
                Ignored::Never => own,
                Ignored::Sometimes => own.min(Ignored::Sometimes),
                Ignored::Always => Ignored::Never,
            };
            (name, own)
        })
    });
    let mut taken = Taken::new();
    for (name, own) in in_blocks {
        let known = taken.entry(name).or_default();
        *known = own.max(*known);
    }
    for name in names {
        // Beside its blocks that is a target of a loop and the like.
        let own = if is_simple {
            takes(statement, &name)
        } else {
            Ignored::Sometimes
        };
        taken.entry(name).or_insert(own);
    }
    taken
}

/// How far a statement without blocks gives the name it binds to something else.
fn takes(statement: &Stmt, name: &str) -> Ignored {
    // `test_a: object` gives it no value, and `test_a = wrapped(test_a)` is the same test still, as is
    // `test_a = Base.test_a`.
    let has_value = statement
        .as_ann_assign_stmt()
        .is_none_or(|one| one.value.is_some());
    if has_value && !Mentions::by(name, statement) {
        Ignored::Always
    } else {
        Ignored::Never
    }
}

/// Whether a name is read somewhere.
struct Mentions<'n> {
    name: &'n str,
    is_read: bool,
}

impl<'n> Mentions<'n> {
    fn by(name: &'n str, statement: &Stmt) -> bool {
        let mut mentions = Self {
            name,
            is_read: false,
        };
        mentions.visit_stmt(statement);
        mentions.is_read
    }
}

impl<'a> Visitor<'a> for Mentions<'_> {
    fn visit_expr(&mut self, expression: &'a Expr) {
        self.is_read |= match expression {
            Expr::Name(name) => name.ctx.is_load() && name.id == self.name,
            Expr::Attribute(member) => member.attr.as_str() == self.name,
            _ => false,
        };
        walk_expr(self, expression);
    }
}

pub(super) fn defined(statement: &Stmt) -> Option<&str> {
    match statement {
        Stmt::FunctionDef(function) => Some(&function.name.id),
        Stmt::ClassDef(class) => Some(&class.name.id),
        _ => None,
    }
}
