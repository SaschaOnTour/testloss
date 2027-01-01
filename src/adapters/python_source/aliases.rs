//! Writes each name that has a known meaning as `module.name`, by the scopes of Python.

use std::collections::BTreeMap;

use ruff_python_ast::visitor::transformer::{Transformer, walk_expr, walk_stmt};
use ruff_python_ast::{
    Expr, ExprAttribute, ExprContext, ExprName, Identifier, ModModule, Stmt, StmtFunctionDef,
};

use super::bound::{Bound, Meaning};

/// What the names mean in the scope at hand. One that it has from elsewhere has no meaning here.
struct Names(BTreeMap<String, Meaning>);

pub(super) fn resolve(module: &mut ModModule) {
    let exit = || ("sys".to_owned(), Some("exit".to_owned()));
    let mut built_in = BTreeMap::new();
    built_in.insert("exit".to_owned(), exit());
    built_in.insert("quit".to_owned(), exit());
    let names = Bound::by(&module.body).within(&built_in);
    Names(names).visit_body(&mut module.body);
}

impl Names {
    /// Its decorators stand in the scope around.
    fn function(&self, function: &mut StmtFunctionDef) {
        let decorators = function.decorator_list.iter_mut();
        decorators.for_each(|decorator| self.visit_decorator(decorator));
        let inside = Bound::by_function(function).within(&self.0);
        Self(inside).visit_body(&mut function.body);
    }
}

impl Transformer for Names {
    fn visit_stmt(&self, statement: &mut Stmt) {
        match statement {
            Stmt::FunctionDef(function) => self.function(function),
            other => walk_stmt(self, other),
        }
    }

    fn visit_expr(&self, expression: &mut Expr) {
        walk_expr(self, expression);
        if let Expr::Name(name) = expression
            && name.ctx == ExprContext::Load
            && let Some(meaning) = self.0.get(name.id.as_str())
        {
            *expression = written(name, meaning);
        }
    }
}

fn written(name: &ExprName, (module, part): &Meaning) -> Expr {
    let module = Expr::Name(ExprName {
        id: module.as_str().into(),
        ..name.clone()
    });
    match part {
        None => module,
        Some(part) => Expr::Attribute(ExprAttribute {
            node_index: name.node_index.clone(),
            range: name.range,
            value: Box::new(module),
            attr: Identifier::new(part, name.range),
            ctx: name.ctx,
        }),
    }
}
