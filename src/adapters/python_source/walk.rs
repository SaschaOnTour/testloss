//! Walks through the syntax tree of a file and notes its functions.

use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Decorator, Expr, ExprCall, Stmt, StmtAssert, StmtClassDef, StmtFunctionDef};
use ruff_text_size::{Ranged, TextSize};

use super::bound::{defined, replaced};
use super::classes::{Classes, Run};
use super::marks::{Said, of_decorators};
use super::parse::Module;
use super::text;
use super::vocabulary::{
    Vocabulary, call_says, is_idle, is_idle_call, is_test, last_name, statement_says,
};
use crate::domain::function::{Assertion, Function, Ignored, LeftOut, Place, Says};

/// All functions of the file, methods and those in other functions included.
pub(super) fn functions(module: &Module, file: &str, vocabulary: Vocabulary) -> Vec<Function> {
    let body = &module.syntax.body;
    let said = Said::by(body, &module.reached);
    let mut walk = Walk {
        module,
        file,
        vocabulary,
        classes: Vec::new(),
        of_file: Classes::of(body, &said, &module.reached),
        ignored: said.of_all(),
        left_out: LeftOut::default(),
        function: None,
        found: Vec::new(),
    };
    walk.scope(body, &said);
    walk.found
}

const IN_FUNCTION: &str = "it stands in a function, where no test run looks";
const NEVER_TAKEN: &str = "it stands in a branch that is never taken";

const TAKEN: &str = "something else of the same name follows and takes its place";

/// Whether the decorator makes a fixture, which `pytest` collects under no name.
fn is_fixture(decorator: &Decorator) -> bool {
    let name = &decorator.expression;
    let name = name.as_call_expr().map_or(name, |call| &call.func);
    last_name(name) == Some("fixture")
}

/// The innermost function around the code at hand.
#[derive(Clone, Copy)]
struct Inside {
    /// Its place among the found ones.
    index: usize,
    /// Whether it is a test that gives itself up. Its assertions stay, as they do under a mark.
    gives_up: bool,
}

struct Walk<'a> {
    module: &'a Module<'a>,
    file: &'a str,
    vocabulary: Vocabulary<'a>,
    /// The classes around the code at hand, outermost first.
    classes: Vec<String>,
    of_file: Classes<'a>,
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
    /// The statements of a file, where a later definition takes the place of an earlier
    /// one, with what is `said` there of those in it.
    fn scope(&mut self, body: &[Stmt], said: &Said) {
        for (statement, replaced) in body.iter().zip(replaced(body)) {
            // What is said of a class is for those made of it too, so the classes know it.
            let function = statement.as_function_def_stmt();
            let own = function.map(|function| said.of_name(&function.name));
            self.member(statement, replaced, own.unwrap_or_default());
        }
    }

    /// A statement of a scope, with the marks that others give it by name.
    fn member(&mut self, statement: &Stmt, replaced: Ignored, own: Ignored) {
        let around = self.ignored;
        self.ignored = around.max(own);
        let replaced = LeftOut {
            ignored: replaced,
            because: TAKEN.to_owned(),
        };
        self.within(replaced, |walk| {
            walk.visit_stmt(statement);
        });
        self.ignored = around;
    }

    /// Goes on with what is left out at least as `left_out` says.
    fn within(&mut self, left_out: LeftOut, go_on: impl FnOnce(&mut Self)) {
        let around = self.left_out.clone();
        self.left_out = around.clone().or_worse(left_out);
        go_on(self);
        self.left_out = around;
    }

    fn function(&mut self, definition: &StmtFunctionDef) {
        let mut function = self.described(definition);
        let gives_up = function.is_test && self.module.reached.gives_itself_up(definition);
        if gives_up {
            function.ignored = Ignored::Always;
        }
        let around = self.function.replace(Inside {
            index: self.found.len(),
            gives_up,
        });
        self.found.push(function);
        self.within(LeftOut::always(IN_FUNCTION), |walk| {
            walk.visit_body(&definition.body);
        });
        self.function = around;
    }

    fn class(&mut self, class: &StmtClassDef) {
        let said = Said::by(&class.body, &self.module.reached);
        self.classes.push(class.name.id.to_string());
        for (statement, replaced) in class.body.iter().zip(replaced(&class.body)) {
            let name = defined(statement);
            let Run { ignored, left_out } = self.of_file.run(class, name);
            let function = statement.as_function_def_stmt();
            let own = function.map_or_default(|function| said.of_name(&function.name));
            self.within(left_out, |walk| {
                walk.member(statement, replaced, own.max(ignored));
            });
        }
        self.classes.pop();
    }

    fn described(&self, definition: &StmtFunctionDef) -> Function {
        let name = definition.name.id.to_string();
        Function {
            is_test: is_test(&name) && !definition.decorator_list.iter().any(is_fixture),
            ignored: self.ignored.max(of_decorators(&definition.decorator_list)),
            left_out: self.left_out.clone().or_worse(self.unreached(definition)),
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

    /// Whether the code never gets to the definition. A skip of the file is a mark for all of it.
    fn unreached(&self, definition: &StmtFunctionDef) -> LeftOut {
        let place = definition.name.range.start();
        if self.module.reached.gets_to_without_skips(place) {
            LeftOut::default()
        } else {
            LeftOut::always(NEVER_TAKEN)
        }
    }

    fn statement(&mut self, assertion: &StmtAssert, statement: &Stmt) {
        let says = statement_says(&assertion.test);
        let text = || text::of_body(std::slice::from_ref(statement));
        let is_idle = is_idle(&assertion.test);
        self.assertion(statement.start(), is_idle, says, text);
        walk_stmt(self, statement);
    }

    fn call(&mut self, call: &ExprCall, expression: &Expr) {
        let Some(name) = last_name(&call.func) else {
            return;
        };
        let place = expression.start();
        if self.vocabulary.is_assertion(&call.func, name) {
            let text = || text::of_expression(expression);
            self.assertion(place, is_idle_call(name, call), call_says(name, call), text);
        }
        let function = self.current(place).filter(|(_, is_reached)| *is_reached);
        function.map(|(function, _)| function.calls.insert(name.to_owned()));
    }

    fn assertion(
        &mut self,
        place: TextSize,
        is_idle: bool,
        says: Says,
        text: impl FnOnce() -> String,
    ) {
        let Some((function, is_reached)) = self.current(place) else {
            return;
        };
        if is_reached && !is_idle {
            function.assertions.push(Assertion { text: text(), says });
        } else {
            function.idle += 1;
        }
    }

    /// The innermost function, and whether it gets to this place.
    fn current(&mut self, place: TextSize) -> Option<(&mut Function, bool)> {
        let Inside { index, gives_up } = self.function?;
        let reached = &self.module.reached;
        let is_reached = reached.gets_to(place) || gives_up && reached.gets_to_without_skips(place);
        Some((self.found.get_mut(index)?, is_reached))
    }
}
