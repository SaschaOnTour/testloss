//! What switches a test off.

use std::iter::once;

use ruff_python_ast::{Decorator, ExceptHandler, Expr, Stmt, StmtAssign};

use super::vocabulary::{is_from, last_name};
use crate::domain::function::Ignored;

/// The variable `pytest` reads the marks of a whole class or file from.
const MARKS_OF_ALL: &str = "pytestmark";
/// The variable that says whether a class or file holds tests at all.
const HOLDS_TESTS: &str = "__test__";

pub(super) fn of_decorators(decorators: &[Decorator]) -> Ignored {
    let marks = decorators.iter().map(|d| of_expression(&d.expression));
    marks.max().unwrap_or_default()
}

/// The marks a class or a file gives to all its tests.
pub(super) fn of_body(body: &[Stmt]) -> Ignored {
    body.iter().map(of_statement).max().unwrap_or_default()
}

fn of_statement(statement: &Stmt) -> Ignored {
    let inner = nested(statement).into_iter().map(of_body);
    let inner = inner.max().unwrap_or_default().min(Ignored::Sometimes);
    let own = match statement {
        Stmt::Assign(one) => of_assignment(one),
        Stmt::Raise(one) => of_error(one.exc.as_deref()),
        Stmt::Expr(one) => of_call(&one.value),
        _ => Ignored::Never,
    };
    own.max(inner)
}

/// `pytestmark = …`, `__test__ = False` and `x = pytest.importorskip(…)`
fn of_assignment(assignment: &StmtAssign) -> Ignored {
    let names: Vec<_> = assignment.targets.iter().filter_map(last_name).collect();
    let value = &assignment.value;
    let is_false = value.as_boolean_literal_expr().is_some_and(|b| !b.value);
    if names.contains(&MARKS_OF_ALL) {
        of_marks(value)
    } else if names.contains(&HOLDS_TESTS) && is_false {
        Ignored::Always
    } else {
        of_call(value)
    }
}

/// `raise SkipTest`, which leaves out the file it stands in.
fn of_error(error: Option<&Expr>) -> Ignored {
    match error.map(called).and_then(last_name) {
        Some("SkipTest") => Ignored::Always,
        _ => Ignored::Never,
    }
}

/// `pytest.skip(…)` and `pytest.importorskip(…)` outside any function
fn of_call(value: &Expr) -> Ignored {
    let calls = |name| {
        let call = value.as_call_expr();
        call.is_some_and(|call| is_from(&call.func, "pytest", name))
    };
    if calls("skip") {
        Ignored::Always
    } else if calls("importorskip") {
        Ignored::Sometimes
    } else {
        Ignored::Never
    }
}

/// The blocks of a statement that run only under a condition.
pub(super) fn nested(statement: &Stmt) -> Vec<&[Stmt]> {
    match statement {
        Stmt::If(choice) => {
            let others = choice.elif_else_clauses.iter().map(|other| &*other.body);
            once(&*choice.body).chain(others).collect()
        }
        Stmt::Try(attempt) => {
            let handlers = attempt.handlers.iter().map(|handler| match handler {
                ExceptHandler::ExceptHandler(handler) => &*handler.body,
            });
            let ends = once(&*attempt.orelse).chain(once(&*attempt.finalbody));
            once(&*attempt.body).chain(handlers).chain(ends).collect()
        }
        _ => Vec::new(),
    }
}

/// One mark, or a list of them.
fn of_marks(marks: &Expr) -> Ignored {
    let list: &[Expr] = match marks {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        one => std::slice::from_ref(one),
    };
    list.iter().map(of_expression).max().unwrap_or_default()
}

fn of_expression(mark: &Expr) -> Ignored {
    match last_name(called(mark)) {
        Some("skip" | "expectedFailure" | "xfail") => Ignored::Always,
        Some("skipIf" | "skipUnless" | "skipif") => Ignored::Sometimes,
        _ => Ignored::Never,
    }
}

/// What is called, or the expression itself if it is no call.
fn called(expression: &Expr) -> &Expr {
    match expression {
        Expr::Call(call) => &call.func,
        name => name,
    }
}
