//! Which statements are never reached, and which names are taken by a later definition.

use std::collections::BTreeMap;
use std::iter::once;

use ruff_python_ast::{
    BoolOp, Expr, ExprBoolOp, ExprCall, Number, Stmt, StmtIf, StmtWith, UnaryOp,
};

use super::vocabulary::{is_from, last_name};
use crate::domain::choice::{Branch, all, always_leaves, any, branches};

/// What catches an error in a `with`, or the skip of a part: `self.subTest(…)`, `subtests.test(…)`
const CATCHING: [&str; 6] = [
    "raises",
    "assertRaises",
    "assertRaisesRegex",
    "suppress",
    "subTest",
    "test",
];

/// How many statements of the block come before the first that nothing passes.
pub(super) fn reached(block: &[Stmt]) -> usize {
    let end = block.iter().position(leaves);
    end.map_or(block.len(), |index| index + 1)
}

/// Whether the function gives itself up as a test, whatever happens before. Where that depends on
/// something it is no loss that is certain.
pub(super) fn gives_itself_up(function: &[Stmt]) -> bool {
    let end = function.iter().find(|statement| leaves(statement));
    end.is_some_and(gives_up)
}

fn gives_up(statement: &Stmt) -> bool {
    let is_skip = |value: &Expr| value.as_call_expr().is_some_and(is_skip);
    match statement {
        Stmt::Expr(expression) => is_skip(&expression.value),
        Stmt::Return(end) => end.value.as_deref().is_some_and(is_skip),
        Stmt::Raise(error) => error.exc.as_deref().is_some_and(is_skip_error),
        Stmt::With(with) => !may_catch(with) && with.body.first().is_some_and(gives_up),
        _ => false,
    }
}

/// Whether the `with` is there to catch an error.
fn may_catch(with: &StmtWith) -> bool {
    let calls = with.items.iter().map(|item| &item.context_expr);
    let calls = calls.filter_map(Expr::as_call_expr);
    let mut names = calls.filter_map(|call| last_name(&call.func));
    names.any(|name| CATCHING.contains(&name))
}

/// Whether nothing passes the statement.
fn leaves(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return(_) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Raise(_) => true,
        Stmt::Expr(expression) => expression.value.as_call_expr().is_some_and(ends_the_test),
        Stmt::If(choice) => {
            let Choice { conditions, bodies } = Choice::of(choice);
            let leaving = bodies.iter().map(|body| body.iter().any(leaves));
            always_leaves(&truths(&conditions), &leaving.collect::<Vec<_>>())
        }
        Stmt::With(with) => {
            gives_up(statement) || with.body.first().is_some_and(leaves_without_error)
        }
        _ => false,
    }
}

/// Whether nothing passes the first statement of a `with`. What stands there may catch any error, as
/// `pytest.raises` does, so nothing may come before that could raise one.
fn leaves_without_error(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return(end) => end.value.as_deref().is_none_or(Expr::is_literal_expr),
        Stmt::Break(_) | Stmt::Continue(_) => true,
        Stmt::With(with) => with.body.first().is_some_and(leaves_without_error),
        _ => false,
    }
}

/// The branches of an `if`.
pub(super) struct Choice<'a> {
    /// An `else` has none.
    pub(super) conditions: Vec<Option<&'a Expr>>,
    pub(super) bodies: Vec<&'a [Stmt]>,
}

impl<'a> Choice<'a> {
    pub(super) fn of(choice: &'a StmtIf) -> Self {
        let others = choice.elif_else_clauses.iter();
        let others = others.map(|other| (other.test.as_ref(), &*other.body));
        let all = once((Some(&*choice.test), &*choice.body)).chain(others);
        let (conditions, bodies) = all.unzip();
        Self { conditions, bodies }
    }

    /// How far each branch is left out.
    pub(super) fn branches(&self) -> Vec<Branch> {
        branches(&truths(&self.conditions))
    }
}

fn truths(conditions: &[Option<&Expr>]) -> Vec<Option<bool>> {
    let truth = |condition: Option<&Expr>| condition.map_or(Some(true), truth);
    conditions.iter().copied().map(truth).collect()
}

fn ends_the_test(call: &ExprCall) -> bool {
    is_skip(call) || is_from(&call.func, "sys", "exit")
}

/// Whether the call ends a test without a result.
fn is_skip(ExprCall { func, .. }: &ExprCall) -> bool {
    let is_from_pytest = is_from(func, "pytest", "skip") || is_from(func, "pytest", "xfail");
    is_from_pytest || is_from(func, "self", "skipTest")
}

/// `SkipTest` or `SkipTest(…)`
pub(super) fn is_skip_error(error: &Expr) -> bool {
    let error = error.as_call_expr().map_or(error, |call| &call.func);
    last_name(error) == Some("SkipTest")
}

/// Whether a condition holds, if that is the same in every run.
pub(super) fn truth(condition: &Expr) -> Option<bool> {
    match condition {
        Expr::BoolOp(parts) => joined(parts),
        Expr::UnaryOp(not) if not.op == UnaryOp::Not => opposite(&not.operand),
        other => constant(other),
    }
}

fn joined(parts: &ExprBoolOp) -> Option<bool> {
    let truths: Vec<_> = parts.values.iter().map(truth).collect();
    match parts.op {
        BoolOp::And => all(&truths),
        BoolOp::Or => any(&truths),
    }
}

fn opposite(condition: &Expr) -> Option<bool> {
    truth(condition).map(|holds| !holds)
}

fn constant(value: &Expr) -> Option<bool> {
    match value {
        Expr::BooleanLiteral(literal) => Some(literal.value),
        Expr::NoneLiteral(_) => Some(false),
        Expr::NumberLiteral(literal) => match &literal.value {
            Number::Int(number) => Some(*number != 0),
            _ => None,
        },
        Expr::StringLiteral(text) => Some(!text.value.is_empty()),
        Expr::Tuple(list) if !list.elts.iter().any(Expr::is_starred_expr) => {
            Some(!list.elts.is_empty())
        }
        _ => None,
    }
}

/// For each statement whether it defines a name that a later one of the block defines again.
pub(super) fn replaced(block: &[Stmt]) -> Vec<bool> {
    let names: Vec<_> = block.iter().map(defined).collect();
    let numbered = names.iter().enumerate();
    let last: BTreeMap<_, _> = numbered.map(|(index, name)| (name, index)).collect();
    let numbered = names.iter().enumerate();
    numbered
        .map(|(index, name)| name.is_some() && last.get(name) != Some(&index))
        .collect()
}

pub(super) fn defined(statement: &Stmt) -> Option<&str> {
    match statement {
        Stmt::FunctionDef(function) => Some(&function.name.id),
        Stmt::ClassDef(class) => Some(&class.name.id),
        _ => None,
    }
}
