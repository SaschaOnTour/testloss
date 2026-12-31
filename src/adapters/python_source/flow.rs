//! Which statements are never reached, and which names are taken by a later definition.

use std::collections::BTreeMap;

use ruff_python_ast::{Expr, ExprCall, Number, Stmt};

use super::vocabulary::{is_from, last_name};

/// How many statements of the block come before the first that nothing passes.
pub(super) fn reached(block: &[Stmt]) -> usize {
    let end = block.iter().position(leaves);
    end.map_or(block.len(), |index| index + 1)
}

fn leaves(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return(_) | Stmt::Raise(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
        Stmt::Expr(expression) => {
            let call = expression.value.as_call_expr();
            call.is_some_and(ends_the_test)
        }
        _ => false,
    }
}

fn ends_the_test(ExprCall { func, .. }: &ExprCall) -> bool {
    is_from(func, "pytest", "skip")
        || is_from(func, "sys", "exit")
        || last_name(func) == Some("skipTest")
}

/// Whether a condition never holds: `False` and `0`.
pub(super) fn is_false(condition: &Expr) -> bool {
    match condition {
        Expr::BooleanLiteral(literal) => !literal.value,
        Expr::NumberLiteral(literal) => matches!(&literal.value, Number::Int(n) if *n == 0),
        _ => false,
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

fn defined(statement: &Stmt) -> Option<&str> {
    match statement {
        Stmt::FunctionDef(function) => Some(&function.name.id),
        Stmt::ClassDef(class) => Some(&class.name.id),
        _ => None,
    }
}
