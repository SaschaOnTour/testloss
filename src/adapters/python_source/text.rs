//! Code as text that formatting and comments do not change (INV-4).

use ruff_python_ast::{Expr, Stmt};
use ruff_python_codegen::{Generator, Indentation};
use ruff_source_file::LineEnding;

/// The statements, each written the one way the generator has for it.
pub(super) fn of_body(body: &[Stmt]) -> String {
    let indentation = Indentation::default();
    let generator = || Generator::new(&indentation, LineEnding::Lf);
    let statements: Vec<_> = body.iter().map(|stmt| generator().stmt(stmt)).collect();
    statements.join("\n")
}

pub(super) fn of_expression(expression: &Expr) -> String {
    Generator::new(&Indentation::default(), LineEnding::Lf).expr(expression)
}
