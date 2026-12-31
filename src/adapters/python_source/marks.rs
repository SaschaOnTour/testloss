//! What switches a test off.

use ruff_python_ast::{Decorator, Expr, Stmt};

use super::vocabulary::last_name;
use crate::domain::function::Ignored;

/// The variable `pytest` reads the marks of a whole class or file from.
const MARKS_OF_ALL: &str = "pytestmark";

pub(super) fn of_decorators(decorators: &[Decorator]) -> Ignored {
    let marks = decorators.iter().map(|d| of_expression(&d.expression));
    marks.max().unwrap_or_default()
}

/// The marks a class or a file gives to all its tests.
pub(super) fn of_body(body: &[Stmt]) -> Ignored {
    let marks = body.iter().filter_map(marks_of_all).map(of_marks);
    marks.max().unwrap_or_default()
}

fn marks_of_all(statement: &Stmt) -> Option<&Expr> {
    let assignment = statement.as_assign_stmt()?;
    let mut names = assignment.targets.iter().filter_map(last_name);
    names
        .any(|name| name == MARKS_OF_ALL)
        .then_some(&*assignment.value)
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
    let mark = match mark {
        Expr::Call(call) => &call.func,
        name => name,
    };
    match last_name(mark) {
        Some("skip" | "expectedFailure" | "xfail") => Ignored::Always,
        Some("skipIf" | "skipUnless" | "skipif") => Ignored::Sometimes,
        _ => Ignored::Never,
    }
}
