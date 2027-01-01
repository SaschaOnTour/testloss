//! What gives a test up, and what keeps that from ending it.

use ruff_python_ast::{Expr, ExprCall, Stmt, StmtWith};

use super::vocabulary::{is_from, last_name};

/// What catches an error in a `with`, or the skip of a part: `self.subTest(…)`, `subtests.test(…)`
const CATCHING: [&str; 6] = [
    "raises",
    "assertRaises",
    "assertRaisesRegex",
    "suppress",
    "subTest",
    "test",
];

/// Whether the `with` begins with a skip that nothing catches.
pub(super) fn gives_up_within(with: &StmtWith) -> bool {
    !may_catch(with) && with.body.first().is_some_and(gives_up)
}

pub(super) fn gives_up(statement: &Stmt) -> bool {
    let is_skip = |value: &Expr| value.as_call_expr().is_some_and(is_skip);
    match statement {
        Stmt::Expr(expression) => is_skip(&expression.value),
        Stmt::Return(end) => end.value.as_deref().is_some_and(is_skip),
        Stmt::Raise(error) => error.exc.as_deref().is_some_and(is_skip_error),
        Stmt::With(with) => gives_up_within(with),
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

/// Whether nothing passes the first statement of a `with`, and no error can come before its end.
pub(super) fn leaves_without_error(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return(end) => end.value.as_deref().is_none_or(Expr::is_literal_expr),
        Stmt::Break(_) | Stmt::Continue(_) => true,
        Stmt::With(with) => with.body.first().is_some_and(leaves_without_error),
        _ => false,
    }
}

/// Whether the call ends a test without a result.
pub(super) fn is_skip(ExprCall { func, .. }: &ExprCall) -> bool {
    let is_from_pytest = is_from(func, "pytest", "skip") || is_from(func, "pytest", "xfail");
    is_from_pytest || is_from(func, "self", "skipTest")
}

/// `SkipTest` or `SkipTest(…)`
pub(super) fn is_skip_error(error: &Expr) -> bool {
    let error = error.as_call_expr().map_or(error, |call| &call.func);
    last_name(error) == Some("SkipTest")
}
