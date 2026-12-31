//! Walks through the syntax tree of a file and notes its functions.

use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Expr, ExprCall, Stmt, StmtAssert, StmtClassDef, StmtFunctionDef};

use super::parse::Module;
use super::vocabulary::{Vocabulary, call_says, is_test, last_name, statement_says};
use super::{marks, text};
use crate::domain::function::{Assertion, Function, Ignored, Place, Says};

/// All functions of the file, methods and those in other functions included.
pub(super) fn functions(module: &Module, file: &str, vocabulary: Vocabulary) -> Vec<Function> {
    let body = &module.parsed.syntax().body;
    let mut walk = Walk {
        module,
        file,
        vocabulary,
        classes: Vec::new(),
        ignored: marks::of_body(body),
        function: None,
        found: Vec::new(),
    };
    walk.visit_body(body);
    walk.found
}

struct Walk<'a> {
    module: &'a Module<'a>,
    file: &'a str,
    vocabulary: Vocabulary<'a>,
    /// The classes around the code at hand, outermost first.
    classes: Vec<String>,
    /// What the file and these classes say of all their tests.
    ignored: Ignored,
    /// The innermost function, as an index into the found ones.
    function: Option<usize>,
    found: Vec<Function>,
}

impl<'a> Visitor<'a> for Walk<'_> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::Assert(assertion) => self.statement(assertion, statement),
            _ => walk_stmt(self, statement),
        }
    }

    fn visit_expr(&mut self, expression: &'a Expr) {
        if let Expr::Call(call) = expression {
            self.call(call, expression);
        }
        walk_expr(self, expression);
    }
}

impl Walk<'_> {
    fn function(&mut self, definition: &StmtFunctionDef) {
        let around = self.function.replace(self.found.len());
        let function = self.described(definition);
        self.found.push(function);
        self.visit_body(&definition.body);
        self.function = around;
    }

    fn class(&mut self, class: &StmtClassDef) {
        let own = marks::of_decorators(&class.decorator_list).max(marks::of_body(&class.body));
        let around = self.ignored;
        self.ignored = around.max(own);
        self.classes.push(class.name.id.to_string());
        self.visit_body(&class.body);
        self.classes.pop();
        self.ignored = around;
    }

    fn described(&self, definition: &StmtFunctionDef) -> Function {
        let name = definition.name.id.to_string();
        Function {
            is_test: is_test(&name),
            ignored: marks::of_decorators(&definition.decorator_list).max(self.ignored),
            place: Place {
                file: self.file.to_owned(),
                line: self.module.line(definition.name.range.start()),
            },
            modules: self.classes.clone(),
            body: text::of_body(&definition.body),
            name,
            ..Function::default()
        }
    }

    fn statement(&mut self, assertion: &StmtAssert, statement: &Stmt) {
        let says = statement_says(&assertion.test);
        self.assertion(says, || text::of_body(std::slice::from_ref(statement)));
        walk_stmt(self, statement);
    }

    fn call(&mut self, call: &ExprCall, expression: &Expr) {
        let Some(name) = last_name(&call.func) else {
            return;
        };
        if self.vocabulary.is_assertion(name) {
            self.assertion(call_says(name, call), || text::of_expression(expression));
        }
        let function = self.current();
        function.map(|function| function.calls.insert(name.to_owned()));
    }

    fn assertion(&mut self, says: Says, text: impl FnOnce() -> String) {
        if let Some(function) = self.current() {
            function.assertions.push(Assertion { text: text(), says });
        }
    }

    fn current(&mut self) -> Option<&mut Function> {
        self.found.get_mut(self.function?)
    }
}
