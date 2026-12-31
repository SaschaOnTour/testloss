//! Walks through the syntax tree of a file and notes its functions.

use std::collections::BTreeSet;

use ruff_python_ast::visitor::{Visitor, walk_body, walk_expr, walk_stmt};
use ruff_python_ast::{Expr, ExprCall, Stmt, StmtAssert, StmtClassDef, StmtFunctionDef};

use super::parse::Module;
use super::vocabulary::{
    Vocabulary, call_says, is_idle, is_idle_call, is_test, last_name, statement_says,
};
use super::{flow, marks, text};
use crate::domain::function::{Assertion, Function, Ignored, LeftOut, Place, Says};

/// All functions of the file, methods and those in other functions included.
pub(super) fn functions(module: &Module, file: &str, vocabulary: Vocabulary) -> Vec<Function> {
    let body = &module.parsed.syntax().body;
    let mut walk = Walk {
        module,
        file,
        vocabulary,
        classes: Vec::new(),
        bases: bases(body),
        ignored: marks::of_body(body),
        left_out: LeftOut::default(),
        function: None,
        found: Vec::new(),
    };
    walk.scope(body);
    walk.found
}

/// How the name of a class begins that `pytest` collects.
const COLLECTED_PREFIX: &str = "Test";

/// The names that the classes of a block have as a base, those of classes within them included.
fn bases(body: &[Stmt]) -> BTreeSet<&str> {
    let classes = body.iter().filter_map(Stmt::as_class_def_stmt);
    let names = classes.flat_map(|class| {
        let own = class.arguments.iter().flat_map(|arguments| &arguments.args);
        own.filter_map(last_name).chain(bases(&class.body))
    });
    names.collect()
}

/// The innermost function around the code at hand.
#[derive(Clone, Copy)]
struct Inside {
    /// Its place among the found ones.
    index: usize,
    /// Whether it never gets to that code.
    is_unreached: bool,
}

struct Walk<'a> {
    module: &'a Module<'a>,
    file: &'a str,
    vocabulary: Vocabulary<'a>,
    /// The classes around the code at hand, outermost first.
    classes: Vec<String>,
    /// The names that classes of the file have as a base.
    bases: BTreeSet<&'a str>,
    /// How far marks of the file and these classes switch their tests off.
    ignored: Ignored,
    /// Whether the code at hand is never seen by a test run.
    left_out: LeftOut,
    function: Option<Inside>,
    found: Vec<Function>,
}

impl<'a> Visitor<'a> for Walk<'_> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::Assert(assertion) => self.statement(assertion, statement),
            Stmt::If(choice) if flow::is_false(&choice.test) => {
                self.unreached(&choice.body);
                for other in &choice.elif_else_clauses {
                    self.visit_elif_else_clause(other);
                }
            }
            Stmt::While(repeat) if flow::is_false(&repeat.test) => {
                self.unreached(&repeat.body);
                self.visit_body(&repeat.orelse);
            }
            _ => walk_stmt(self, statement),
        }
    }

    fn visit_body(&mut self, body: &'a [Stmt]) {
        let (reached, behind) = body.split_at(flow::reached(body));
        walk_body(self, reached);
        self.unreached(behind);
    }

    fn visit_expr(&mut self, expression: &'a Expr) {
        if let Expr::Call(call) = expression {
            self.call(call, expression);
        }
        walk_expr(self, expression);
    }
}

impl Walk<'_> {
    /// The statements of a file or a class, where a later definition takes the place of an earlier
    /// one.
    fn scope(&mut self, body: &[Stmt]) {
        for (statement, is_replaced) in body.iter().zip(flow::replaced(body)) {
            let because = "another of the same name follows and takes its place";
            let replaced = is_replaced.then(|| LeftOut::always(because));
            self.within(replaced.unwrap_or_default(), |walk| {
                walk.visit_stmt(statement);
            });
        }
    }

    /// Goes on with what is left out at least as `left_out` says.
    fn within(&mut self, left_out: LeftOut, go_on: impl FnOnce(&mut Self)) {
        let around = self.left_out.clone();
        self.left_out = around.clone().or_worse(left_out);
        go_on(self);
        self.left_out = around;
    }

    fn unreached(&mut self, body: &[Stmt]) {
        let around = self.function;
        self.function = around.map(|function| Inside {
            is_unreached: true,
            ..function
        });
        walk_body(self, body);
        self.function = around;
    }

    fn function(&mut self, definition: &StmtFunctionDef) {
        let around = self.function.replace(Inside {
            index: self.found.len(),
            is_unreached: false,
        });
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
        self.within(self.uncollected(class), |walk| walk.scope(&class.body));
        self.classes.pop();
        self.ignored = around;
    }

    /// `pytest` collects classes by their name, and `unittest` those with a base of its own.
    fn uncollected(&self, class: &StmtClassDef) -> LeftOut {
        let name = class.name.as_str();
        let has_base = class.arguments.as_ref().is_some_and(|a| !a.args.is_empty());
        if name.starts_with(COLLECTED_PREFIX) || has_base || self.bases.contains(name) {
            LeftOut::default()
        } else {
            LeftOut::always(format!(
                "pytest does not collect a class {name} that has no base"
            ))
        }
    }

    fn described(&self, definition: &StmtFunctionDef) -> Function {
        let name = definition.name.id.to_string();
        Function {
            is_test: is_test(&name),
            ignored: marks::of_decorators(&definition.decorator_list).max(self.ignored),
            left_out: self.left_out.clone(),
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
        let text = || text::of_body(std::slice::from_ref(statement));
        self.assertion(is_idle(&assertion.test), says, text);
        walk_stmt(self, statement);
    }

    fn call(&mut self, call: &ExprCall, expression: &Expr) {
        let Some(name) = last_name(&call.func) else {
            return;
        };
        if self.vocabulary.is_assertion(name) {
            let text = || text::of_expression(expression);
            self.assertion(is_idle_call(name, call), call_says(name, call), text);
        }
        let function = self.current().filter(|(_, is_unreached)| !is_unreached);
        function.map(|(function, _)| function.calls.insert(name.to_owned()));
    }

    fn assertion(&mut self, is_idle: bool, says: Says, text: impl FnOnce() -> String) {
        let Some((function, is_unreached)) = self.current() else {
            return;
        };
        if is_idle || is_unreached {
            function.idle += 1;
        } else {
            function.assertions.push(Assertion { text: text(), says });
        }
    }

    /// The innermost function, and whether it never gets to the code at hand.
    fn current(&mut self) -> Option<(&mut Function, bool)> {
        let Inside {
            index,
            is_unreached,
        } = self.function?;
        Some((self.found.get_mut(index)?, is_unreached))
    }
}
