//! Walks through the syntax tree of a file and notes its functions.

use std::collections::BTreeSet;
use std::iter::once;

use ruff_python_ast::visitor::{Visitor, walk_body, walk_expr, walk_stmt};
use ruff_python_ast::{
    Decorator, Expr, ExprCall, Stmt, StmtAssert, StmtClassDef, StmtFunctionDef, StmtIf, StmtWhile,
};

use super::marks::{Marks, holds_tests, switched_on};
use super::parse::Module;
use super::vocabulary::{
    Vocabulary, call_says, is_idle, is_idle_call, is_test, last_name, statement_says,
};
use super::{flow, text};
use crate::domain::function::{Assertion, Function, Ignored, LeftOut, Place, Says};

/// All functions of the file, methods and those in other functions included.
pub(super) fn functions(module: &Module, file: &str, vocabulary: Vocabulary) -> Vec<Function> {
    let body = &module.syntax.body;
    let marks = Marks::of(body);
    let classes = classes(body);
    let mut walk = Walk {
        module,
        file,
        vocabulary,
        classes: Vec::new(),
        bases: bases(&classes),
        taken_up: taken_up(body, &classes),
        ignored: marks.of_body(body),
        marks,
        left_out: LeftOut::default(),
        function: None,
        found: Vec::new(),
    };
    walk.scope(body);
    walk.found
}

const IN_FUNCTION: &str = "it stands in a function, where no test run looks";
const NEVER_TAKEN: &str = "it stands in a branch that is never taken";

/// How the name of a class begins that `pytest` collects.
const COLLECTED_PREFIX: &str = "Test";

/// The classes of a block, those within them included.
fn classes(body: &[Stmt]) -> Vec<&StmtClassDef> {
    let classes = body.iter().filter_map(Stmt::as_class_def_stmt);
    let with_inner = classes.flat_map(|class| once(class).chain(self::classes(&class.body)));
    with_inner.collect()
}

/// The names of the classes that one of these has as a base.
fn bases<'a>(classes: &[&'a StmtClassDef]) -> BTreeSet<&'a str> {
    let arguments = classes.iter().flat_map(|class| &class.arguments);
    let bases = arguments.flat_map(|arguments| &arguments.args);
    // `Base[int]`
    let bases = bases.map(|base| base.as_subscript_expr().map_or(base, |base| &base.value));
    bases.filter_map(last_name).collect()
}

/// The names of the classes whose tests another one takes up, be it through a third: for that one
/// `__test__ = True` is said, so that a `False` of theirs is not for it.
fn taken_up<'a>(file: &[Stmt], classes: &[&'a StmtClassDef]) -> BTreeSet<&'a str> {
    let from_outside = switched_on(file);
    let says_so = |class: &&&StmtClassDef| {
        from_outside.contains(class.name.as_str())
            || class.body.iter().any(|one| holds_tests(one, true))
    };
    let mut open: Vec<_> = classes.iter().filter(says_so).copied().collect();
    let bases_of_all = bases(classes);
    let hands_on = classes.iter().filter(|class| sets_up_others(class));
    let hands_on = hands_on.map(|class| class.name.as_str());
    let mut names: BTreeSet<_> = hands_on
        .filter(|name| bases_of_all.contains(name))
        .collect();
    while let Some(class) = open.pop() {
        for name in bases(&[class]) {
            if names.insert(name) {
                open.extend(classes.iter().filter(|class| class.name.as_str() == name));
            }
        }
    }
    names
}

/// Whether the class has a say in those that have it as a base, and so in their `__test__` too.
fn sets_up_others(class: &StmtClassDef) -> bool {
    let mut functions = class.body.iter().filter_map(Stmt::as_function_def_stmt);
    functions.any(|function| function.name.as_str() == "__init_subclass__")
}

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
    /// Those of them whose tests run there, whatever they say themselves.
    taken_up: BTreeSet<&'a str>,
    marks: Marks<'a>,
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
            Stmt::If(choice) => self.choice(choice),
            Stmt::While(repeat) => self.repeated(repeat),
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
        let by_name = self.marks.of_names(body);
        for (statement, is_replaced) in body.iter().zip(flow::replaced(body)) {
            let own = flow::defined(statement).and_then(|name| by_name.get(name));
            self.member(statement, is_replaced, own.copied().unwrap_or_default());
        }
    }

    /// A statement of a scope, with the marks that others give it by name.
    fn member(&mut self, statement: &Stmt, is_replaced: bool, own: Ignored) {
        let around = self.ignored;
        self.ignored = around.max(own);
        let because = "another of the same name follows and takes its place";
        let replaced = is_replaced.then(|| LeftOut::always(because));
        self.within(replaced.unwrap_or_default(), |walk| {
            walk.visit_stmt(statement);
        });
        self.ignored = around;
    }

    fn repeated(&mut self, repeat: &StmtWhile) {
        self.visit_expr(&repeat.test);
        let is_unreached = flow::truth(&repeat.test).is_some_and(|holds| !holds);
        self.branch(&repeat.body, is_unreached);
        self.visit_body(&repeat.orelse);
    }

    /// Of an `if` whose condition is a constant only one branch is ever taken.
    fn choice(&mut self, choice: &StmtIf) {
        let choice = flow::Choice::of(choice);
        let bodies = choice.bodies.iter().zip(choice.branches());
        for ((body, branch), condition) in bodies.zip(&choice.conditions) {
            if let Some(condition) = condition {
                self.visit_expr(condition);
            }
            self.branch(body, branch.body == Ignored::Always);
        }
    }

    fn branch(&mut self, body: &[Stmt], is_unreached: bool) {
        if is_unreached {
            self.unreached(body);
        } else {
            self.visit_body(body);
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
        self.within(LeftOut::always(NEVER_TAKEN), |walk| walk_body(walk, body));
        self.function = around;
    }

    fn function(&mut self, definition: &StmtFunctionDef) {
        let around = self.function.replace(Inside {
            index: self.found.len(),
            is_unreached: false,
        });
        let mut function = self.described(definition);
        // Its assertions stay, as they do under a mark.
        let gives_up = flow::gives_itself_up(&definition.body);
        if gives_up {
            function.ignored = Ignored::Always;
        }
        self.found.push(function);
        self.within(LeftOut::always(IN_FUNCTION), |walk| {
            if gives_up {
                walk_body(walk, &definition.body);
            } else {
                walk.visit_body(&definition.body);
            }
        });
        self.function = around;
    }

    fn class(&mut self, class: &StmtClassDef) {
        let own = self.marks.of_decorators(&class.decorator_list);
        let of_body = if self.taken_up.contains(class.name.as_str()) {
            self.marks.of_shared(&class.body)
        } else {
            self.marks.of_body(&class.body)
        };
        let own = own.max(of_body);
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
            is_test: is_test(&name) && !definition.decorator_list.iter().any(is_fixture),
            ignored: self
                .ignored
                .max(self.marks.of_decorators(&definition.decorator_list)),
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
        if self.vocabulary.is_assertion(&call.func, name) {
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
