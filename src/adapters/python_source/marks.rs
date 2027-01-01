//! What switches a test off.

use std::collections::BTreeMap;

use ruff_python_ast::{Decorator, Expr, Stmt};
use ruff_text_size::Ranged;

use super::flow::{Reached, blocks, truth};
use super::skips::is_skip_error;
use super::vocabulary::{is_from, last_name, listed, root};
use crate::domain::choice::Ways;
use crate::domain::function::Ignored;

/// The variable `pytest` reads the marks of a whole class or file from, or of one test.
const MARKS_OF_ALL: &str = "pytestmark";
/// The variable that says whether a class, a file or a function holds tests at all.
const HOLDS_TESTS: &str = "__test__";

/// The variable of a class or a file, or, with its name, of something in it: `test_a.__test__`
type Variable<'a> = (Option<&'a str>, &'a str);

/// What a class or a file says of its tests when it is read from its first statement to its last.
#[derive(Clone, Default)]
pub(super) struct Said<'a> {
    /// How far each variable switches off what it stands for. What was said last counts.
    variables: BTreeMap<Variable<'a>, Ignored>,
    /// How far it gives itself up as a whole: `pytest.skip(…)` outside any function
    given_up: Ignored,
}

impl<'a> Said<'a> {
    pub(super) fn by(body: &'a [Stmt], reached: &Reached) -> Self {
        let mut said = Self::default();
        said.read(body, reached, Ignored::Never);
        said
    }

    /// How far it switches all its tests off.
    pub(super) fn of_all(&self) -> Ignored {
        self.of_marks()
            .max(self.of_test_variable_at(None).unwrap_or_default())
    }

    /// How far its `__test__` does, or that of what has this name in it, if there is one.
    pub(super) fn of_test_variable_at(&self, name: Option<&str>) -> Option<Ignored> {
        self.variables.get(&(name, HOLDS_TESTS)).copied()
    }

    /// How far the marks do that are given to what has this name in it.
    pub(super) fn of_marks_at(&self, name: Option<&str>) -> Ignored {
        self.variable(name, MARKS_OF_ALL)
    }

    /// How far its marks do.
    pub(super) fn of_marks(&self) -> Ignored {
        self.of_marks_at(None).max(self.given_up)
    }

    /// How far it switches off what stands in it by this name.
    pub(super) fn of_name(&self, name: &str) -> Ignored {
        let variable = self.of_test_variable_at(Some(name));
        self.of_marks_at(Some(name))
            .max(variable.unwrap_or_default())
    }

    fn variable(&self, of: Option<&str>, name: &str) -> Ignored {
        self.variables.get(&(of, name)).copied().unwrap_or_default()
    }

    /// Reads on with statements that are left out as far as `left_out` says.
    fn read(&mut self, body: &'a [Stmt], reached: &Reached, left_out: Ignored) {
        let body = body.iter();
        let body = body.filter(|one| reached.gets_to_without_skips(one.start()));
        body.for_each(|statement| self.statement(statement, reached, left_out));
    }

    fn statement(&mut self, statement: &'a Stmt, reached: &Reached, left_out: Ignored) {
        self.given_up = self.given_up.max(given_up_by(statement, left_out));
        self.assign(statement);
        let blocks = blocks(statement).into_iter();
        blocks.for_each(|(block, own)| self.block(block, reached, left_out.max(own)));
    }

    fn block(&mut self, block: &'a [Stmt], reached: &Reached, left_out: Ignored) {
        match left_out {
            Ignored::Never => self.read(block, reached, left_out),
            Ignored::Sometimes => {
                let mut with_it = self.clone();
                with_it.read(block, reached, left_out);
                self.or(with_it);
            }
            Ignored::Always => {}
        }
    }

    /// Takes in what is said where a condition holds. What is not the same either way holds sometimes, and
    /// what was not said before leaves nothing out.
    fn or(&mut self, other: Self) {
        self.given_up = other.given_up;
        for (variable, ignored) in other.variables {
            let before = self.variables.get(&variable).copied().unwrap_or_default();
            if before != ignored {
                self.variables.insert(variable, Ignored::Sometimes);
            }
        }
    }

    fn assign(&mut self, statement: &'a Stmt) {
        for (target, value) in assigned(statement) {
            self.marked(target, value);
            let Some(name) = last_name(target) else {
                continue;
            };
            let of = target.as_attribute_expr().map(|one| last_name(&one.value));
            let ignored = match name {
                MARKS_OF_ALL => of_marks(value),
                HOLDS_TESTS => left_out_unless(truth(value)),
                _ => continue,
            };
            match of {
                // `x().__test__` and the like stand for nothing that is known.
                Some(None) => {}
                of => {
                    self.variables.insert((of.flatten(), name), ignored);
                }
            }
        }
    }

    /// Takes in a mark that is given by a call and not by `@`.
    fn marked(&mut self, target: &'a Expr, value: &Expr) {
        let name = target.as_name_expr().map(|name| name.id.as_str());
        let mark = name.and_then(|name| Some((name, made_of(name, value)?)));
        let mark = mark.map(|(name, ignored)| ((Some(name), MARKS_OF_ALL), ignored));
        self.variables.extend(mark);
    }
}

/// What a call makes of the thing of this name: `test_a = pytest.mark.skip(test_a)`
fn made_of(name: &str, value: &Expr) -> Option<Ignored> {
    let call = value.as_call_expr()?;
    let mut arguments = call.arguments.args.iter().filter_map(Expr::as_name_expr);
    let is_of_it = arguments.any(|argument| argument.id == name);
    is_of_it.then(|| of_mark(&call.func))
}

fn left_out_unless(holds: Option<bool>) -> Ignored {
    holds.map_or(Ways::ANY, Ways::from).leaves_out(true)
}

pub(super) fn of_decorators(decorators: &[Decorator]) -> Ignored {
    let marks = decorators.iter().map(|d| of_mark(&d.expression));
    marks.max().unwrap_or_default()
}

/// One mark, or a list of them.
fn of_marks(marks: &Expr) -> Ignored {
    let marks = listed(marks).iter().map(of_mark);
    marks.max().unwrap_or_default()
}

fn of_mark(mark: &Expr) -> Ignored {
    let (function, arguments) = match mark {
        Expr::Call(call) => (&*call.func, Some(&call.arguments)),
        name => (name, None),
    };
    let Some(switch) = last_name(function).filter(|_| is_known(function)) else {
        return Ignored::Never;
    };
    let named = arguments.and_then(|all| all.find_keyword("condition"));
    let named = named.map(|one| std::slice::from_ref(&one.value));
    let conditions = named
        .or(arguments.map(|all| &*all.args))
        .unwrap_or_default();
    let any = || any_holds(conditions);
    let first = || any_holds(conditions.get(..1).unwrap_or_default());
    match switch {
        "skip" | "expectedFailure" => Ignored::Always,
        // Any of them switches off, and so does the mark without one.
        "skipif" | "xfail" if conditions.is_empty() => Ignored::Always,
        "skipif" | "xfail" => any().leaves_out(false),
        "skipIf" | "skipUnless" if conditions.is_empty() => Ignored::Sometimes,
        "skipIf" => first().leaves_out(false),
        "skipUnless" => first().leaves_out(true),
        _ => Ignored::Never,
    }
}

fn any_holds(conditions: &[Expr]) -> Ways {
    let conditions = conditions.iter().map(when_run);
    conditions.fold(Ways::FAILS, Ways::or)
}

/// Whether the condition of a mark holds. A text is one that `pytest` runs as code.
fn when_run(condition: &Expr) -> Ways {
    let truth = truth(condition).filter(|_| !condition.is_string_literal_expr());
    truth.map_or(Ways::ANY, Ways::from)
}

/// Whether it is something of `pytest` or `unittest`, and no function that only has the name.
fn is_known(path: &Expr) -> bool {
    let module = path.as_attribute_expr().and_then(|one| root(&one.value));
    module.is_some_and(|module| matches!(module.id.as_str(), "pytest" | "unittest"))
}

/// What a statement gives a value to, and that value.
fn assigned(statement: &Stmt) -> Vec<(&Expr, &Expr)> {
    match statement {
        Stmt::Assign(one) => {
            let targets = one.targets.iter();
            targets.map(|target| (target, &*one.value)).collect()
        }
        Stmt::AnnAssign(one) => {
            let value = one.value.iter();
            value.map(|value| (&*one.target, &**value)).collect()
        }
        _ => Vec::new(),
    }
}

/// How far the statement leaves out the file it stands in, if it is left out itself as far as `left_out`
/// says.
fn given_up_by(statement: &Stmt, left_out: Ignored) -> Ignored {
    let as_a_whole = match left_out {
        Ignored::Never => Ignored::Always,
        other => other,
    };
    let for_certain = gives_up(statement).then_some(as_a_whole);
    let perhaps = may_give_up(statement).then_some(Ignored::Sometimes);
    for_certain.max(perhaps).unwrap_or_default()
}

/// `pytest.skip(…)` or `raise SkipTest`
fn gives_up(statement: &Stmt) -> bool {
    match statement {
        Stmt::Raise(one) => one.exc.as_deref().is_some_and(is_skip_error),
        other => calls(other, "skip"),
    }
}

/// `pytest.importorskip(…)`
fn may_give_up(statement: &Stmt) -> bool {
    calls(statement, "importorskip")
}

fn calls(statement: &Stmt, name: &str) -> bool {
    let value = match statement {
        Stmt::Expr(one) => Some(&*one.value),
        Stmt::Assign(one) => Some(&*one.value),
        Stmt::AnnAssign(one) => one.value.as_deref(),
        _ => None,
    };
    let call = value.and_then(Expr::as_call_expr);
    call.is_some_and(|call| is_from(&call.func, "pytest", name))
}
