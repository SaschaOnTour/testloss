//! What switches a test off.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::once;

use ruff_python_ast::{Decorator, ExceptHandler, Expr, Stmt};

use super::flow::{is_skip_error, truth};
use super::vocabulary::{is_from, last_name};
use crate::domain::function::Ignored;

/// The variable `pytest` reads the marks of a whole class or file from, or of one test.
const MARKS_OF_ALL: &str = "pytestmark";
/// The variable that says whether a class, a file or a function holds tests at all.
const HOLDS_TESTS: &str = "__test__";

/// The marks of a file.
pub(super) struct Marks<'a> {
    /// How far a test is switched off by the names that the file gives to marks of its own.
    named: BTreeMap<&'a str, Ignored>,
}

impl<'a> Marks<'a> {
    pub(super) fn of(file: &'a [Stmt]) -> Self {
        let mut marks = Self {
            named: BTreeMap::new(),
        };
        for (target, value) in file.iter().flat_map(assigned) {
            marks.name(target, value);
        }
        marks
    }

    /// Notes what the name stands for from here on. A mark can be made of those before it.
    fn name(&mut self, target: &'a Expr, value: &Expr) {
        let ignored = self.of_expression(value);
        let name = target.as_name_expr();
        self.named
            .extend(name.map(|name| (name.id.as_str(), ignored)));
    }

    pub(super) fn of_decorators(&self, decorators: &[Decorator]) -> Ignored {
        let marks = decorators.iter().map(|d| self.of_expression(&d.expression));
        marks.max().unwrap_or_default()
    }

    /// The marks a class or a file gives to all its tests.
    pub(super) fn of_body(&self, body: &[Stmt]) -> Ignored {
        let marks = body.iter().map(|statement| self.of_statement(statement));
        marks.max().unwrap_or_default()
    }

    /// The marks of a class whose tests another class takes up, so its own `__test__` does not matter.
    pub(super) fn of_shared(&self, body: &[Stmt]) -> Ignored {
        let others = body
            .iter()
            .filter(|statement| !holds_tests(statement, false));
        let marks = others.map(|statement| self.of_statement(statement));
        marks.max().unwrap_or_default()
    }

    /// The marks that a class or a file gives to what stands in it by name: `test_a.__test__ = False`
    pub(super) fn of_names<'b>(&self, body: &'b [Stmt]) -> BTreeMap<&'b str, Ignored> {
        let assigned = body.iter().flat_map(assigned);
        let of_names = assigned.filter_map(|(target, value)| {
            let name = target.as_attribute_expr()?.value.as_name_expr()?;
            Some((name.id.as_str(), self.of_variable(target, value)))
        });
        let mut names = BTreeMap::new();
        for (name, ignored) in of_names {
            let known: &mut Ignored = names.entry(name).or_default();
            *known = ignored.max(*known);
        }
        names
    }

    fn of_statement(&self, statement: &Stmt) -> Ignored {
        let inner = nested(statement).into_iter().map(|body| self.of_body(body));
        let inner = inner.max().unwrap_or_default().min(Ignored::Sometimes);
        let own = match statement {
            // It leaves out the file it stands in.
            Stmt::Raise(one) if one.exc.as_deref().is_some_and(is_skip_error) => Ignored::Always,
            Stmt::Expr(one) => of_call(&one.value),
            other => {
                let assigned = assigned(other).into_iter();
                let own = assigned.map(|(target, value)| match target {
                    Expr::Name(_) => self.of_variable(target, value).max(of_call(value)),
                    _ => of_call(value),
                });
                own.max().unwrap_or_default()
            }
        };
        own.max(inner)
    }

    /// `pytestmark = …` and `__test__ = False`, by themselves or as the attribute of a test.
    fn of_variable(&self, target: &Expr, value: &Expr) -> Ignored {
        let name = last_name(target);
        let marks = name.filter(|name| *name == MARKS_OF_ALL);
        let marks = marks.map(|_| self.of_marks(value));
        let holds = name.filter(|name| *name == HOLDS_TESTS);
        let holds = holds.and_then(|_| truth(value)).filter(|holds| !holds);
        let none = holds.map(|_| Ignored::Always);
        marks.or(none).unwrap_or_default()
    }

    /// One mark, or a list of them.
    fn of_marks(&self, marks: &Expr) -> Ignored {
        let list: &[Expr] = match marks {
            Expr::List(list) => &list.elts,
            Expr::Tuple(tuple) => &tuple.elts,
            one => std::slice::from_ref(one),
        };
        let marks = list.iter().map(|mark| self.of_expression(mark));
        marks.max().unwrap_or_default()
    }

    fn of_expression(&self, mark: &Expr) -> Ignored {
        let called = called(mark);
        let name = last_name(called);
        let own = name.filter(|_| called.is_name_expr());
        let own = own.and_then(|name| self.named.get(name).copied());
        let known = name.and_then(Switch::named);
        let known = known.map(|switch| {
            let truth = condition(mark).map(when_run);
            truth.map_or(switch.without_condition, |truth| switch.under(truth))
        });
        known.or(own).unwrap_or_default()
    }
}

/// A mark that `unittest` and `pytest` know.
struct Switch {
    /// Which value of its condition switches the test off, if it takes one.
    wanted: Option<bool>,
    without_condition: Ignored,
}

impl Switch {
    fn named(name: &str) -> Option<Self> {
        let (wanted, without_condition) = match name {
            "skip" | "expectedFailure" => (None, Ignored::Always),
            "skipIf" | "skipif" => (Some(true), Ignored::Sometimes),
            "skipUnless" => (Some(false), Ignored::Sometimes),
            "xfail" => (Some(true), Ignored::Always),
            _ => return None,
        };
        Some(Self {
            wanted,
            without_condition,
        })
    }

    /// How far it switches off if its condition holds, or if the run decides that.
    fn under(&self, condition: Option<bool>) -> Ignored {
        match (self.wanted, condition) {
            (Some(wanted), Some(holds)) if holds == wanted => Ignored::Always,
            (Some(_), Some(_)) => Ignored::Never,
            (Some(_), None) => Ignored::Sometimes,
            (None, _) => self.without_condition,
        }
    }
}

fn condition(mark: &Expr) -> Option<&Expr> {
    let arguments = &mark.as_call_expr()?.arguments;
    arguments.find_argument_value("condition", 0)
}

/// Whether the condition of a mark holds. A text is one that `pytest` runs as code.
fn when_run(condition: &Expr) -> Option<bool> {
    truth(condition).filter(|_| !condition.is_string_literal_expr())
}

/// Whether the statement is `__test__ = …` with this value.
pub(super) fn holds_tests(statement: &Stmt, wanted: bool) -> bool {
    let mut assigned = assigned(statement).into_iter();
    assigned
        .any(|(name, value)| last_name(name) == Some(HOLDS_TESTS) && truth(value) == Some(wanted))
}

/// The classes of which the file says so from outside: `TestA.__test__ = True`
pub(super) fn switched_on(file: &[Stmt]) -> BTreeSet<&str> {
    let statements = file.iter().filter(|statement| holds_tests(statement, true));
    let targets = statements.flat_map(assigned).map(|(target, _)| target);
    let classes = targets.filter_map(|target| target.as_attribute_expr()?.value.as_name_expr());
    classes.map(|class| class.id.as_str()).collect()
}

/// What a statement gives a value to, and that value.
fn assigned(statement: &Stmt) -> Vec<(&Expr, &Expr)> {
    match statement {
        Stmt::Assign(one) => one
            .targets
            .iter()
            .map(|target| (target, &*one.value))
            .collect(),
        Stmt::AnnAssign(one) => {
            let value = one.value.iter();
            value.map(|value| (&*one.target, &**value)).collect()
        }
        _ => Vec::new(),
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

/// What is called, or the expression itself if it is no call.
fn called(expression: &Expr) -> &Expr {
    match expression {
        Expr::Call(call) => &call.func,
        name => name,
    }
}
