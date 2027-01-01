//! Which places of a file are never reached, as far as constants, `return` and the like say it, and which
//! tests give themselves up.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::once;

use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{
    BoolOp, ExceptHandler, Expr, ExprBoolOp, ExprCall, ExprIf, MatchCase, Stmt, StmtFor,
    StmtFunctionDef, StmtIf, StmtMatch, StmtTry, StmtWhile, StmtWith, UnaryOp,
};
use ruff_text_size::{Ranged, TextSize};

use super::skips::{gives_up, gives_up_within, is_skip, is_skip_error, leaves_without_error};
use super::vocabulary::{constant, is_from};
use crate::domain::choice::{Ways, branches, of_branches};
use crate::domain::course::{Course, Follow};
use crate::domain::function::Ignored;
use crate::domain::reach::Reach;

/// Where the code of a file gets.
pub(super) struct Reached {
    /// As the file is written.
    as_written: Reach<TextSize>,
    /// The same if no test gave itself up.
    without_skips: Reach<TextSize>,
    /// Where the bodies of the functions begin that always give themselves up.
    given_up: BTreeSet<TextSize>,
}

impl Reached {
    pub(super) fn of(file: &[Stmt]) -> Self {
        let run = |skip| {
            let mut flow = Flow::new(skip);
            flow.visit_body(file);
            flow
        };
        let (written, without_skips) = (run(Ways::LEAVES), run(Ways::ANY));
        // Here a skip is no end at all, so what ends in none of the known ways ends with one.
        let only_others = run(Ways::NONE).functions;
        let ends = written.functions.iter().filter(|(_, ways)| ways.leaves());
        let given_up = ends.filter(|(body, _)| only_others.get(body) == Some(&Ways::NONE));
        Self {
            given_up: given_up.map(|(body, _)| *body).collect(),
            as_written: written.course.reach,
            without_skips: without_skips.course.reach,
        }
    }

    /// Whether the function gives itself up as a test, whatever happens in it. Where that depends on
    /// something it is no loss that is certain.
    pub(super) fn gives_itself_up(&self, function: &StmtFunctionDef) -> bool {
        self.given_up.contains(&start_of(&function.body))
    }

    /// Whether the code gets there.
    pub(super) fn gets_to(&self, place: TextSize) -> bool {
        self.as_written.gets_to(place)
    }

    /// The same if no test and no file gave itself up.
    pub(super) fn gets_to_without_skips(&self, place: TextSize) -> bool {
        self.without_skips.gets_to(place)
    }
}

/// Whether the condition holds, if that is the same in every run.
pub(super) fn truth(condition: &Expr) -> Option<bool> {
    Flow::new(Ways::LEAVES).ways(condition).truth()
}

/// The blocks of a statement that do not simply run behind it, each with how far it is left out.
pub(super) fn blocks(statement: &Stmt) -> Vec<(&[Stmt], Ignored)> {
    let sometimes = |block| (block, Ignored::Sometimes);
    match statement {
        Stmt::If(choice) => {
            let (conditions, bodies) = clauses(choice);
            let conditions = conditions.iter().map(|condition| {
                condition.map_or(Ways::HOLDS, |one| Flow::new(Ways::LEAVES).ways(one))
            });
            let branches = branches(&conditions.collect::<Vec<_>>());
            let left_out = branches.iter().map(|branch| branch.body);
            bodies.into_iter().zip(left_out).collect()
        }
        Stmt::Try(attempt) => {
            let blocks = once(&*attempt.body).chain(handlers(attempt));
            let blocks = blocks.chain(once(&*attempt.orelse)).map(sometimes);
            let end = (&*attempt.finalbody, Ignored::Never);
            blocks.chain(once(end)).collect()
        }
        Stmt::With(with) => vec![(&with.body, Ignored::Never)],
        Stmt::For(each) => once(sometimes(&each.body))
            .chain(once(sometimes(&each.orelse)))
            .collect(),
        Stmt::While(repeat) => once(sometimes(&repeat.body))
            .chain(once(sometimes(&repeat.orelse)))
            .collect(),
        Stmt::Match(choice) => {
            let cases = choice.cases.iter();
            cases.map(|case| sometimes(&case.body)).collect()
        }
        _ => Vec::new(),
    }
}

/// The conditions of an `if`, of which an `else` has none, and what stands under each.
type Clauses<'a> = (Vec<Option<&'a Expr>>, Vec<&'a [Stmt]>);

fn clauses(choice: &StmtIf) -> Clauses<'_> {
    let others = choice.elif_else_clauses.iter();
    let others = others.map(|other| (other.test.as_ref(), &*other.body));
    let all = once((Some(&*choice.test), &*choice.body)).chain(others);
    all.unzip()
}

fn handlers(attempt: &StmtTry) -> impl Iterator<Item = &[Stmt]> {
    attempt.handlers.iter().map(|handler| match handler {
        ExceptHandler::ExceptHandler(handler) => &*handler.body,
    })
}

fn start_of(block: &[Stmt]) -> TextSize {
    block.first().map_or_default(Ranged::start)
}

fn range_of(block: &[Stmt]) -> (TextSize, TextSize) {
    let end = block.last().map_or_default(Ranged::end);
    (start_of(block), end)
}

/// Where it begins and what stands behind it.
fn places(part: &impl Ranged) -> (TextSize, TextSize) {
    (part.start(), part.end())
}

struct Flow {
    course: Course<TextSize>,
    /// How a test ends that gives itself up.
    skip: Ways,
    /// How each function can end, by the place where its body begins.
    functions: BTreeMap<TextSize, Ways>,
}

impl Flow {
    fn new(skip: Ways) -> Self {
        Self {
            course: Course::new(),
            skip,
            functions: BTreeMap::new(),
        }
    }

    fn block(&mut self, block: &[Stmt]) -> Ways {
        self.alone(|flow| flow.visit_body(block))
    }

    /// The block, which runs only if `is_reached`.
    fn branch(&mut self, is_reached: bool, block: &[Stmt]) -> Ways {
        self.only_if(is_reached, || range_of(block), |flow| flow.block(block))
    }

    /// The expression, which runs only if `is_reached`.
    fn part(&mut self, is_reached: bool, part: &Expr) -> Ways {
        self.only_if(is_reached, || places(part), |flow| flow.ways(part))
    }

    fn statement(&mut self, statement: &Stmt) -> Ways {
        match statement {
            Stmt::FunctionDef(function) => self.function(function),
            // That of a skip never comes back.
            Stmt::Return(_) if gives_up(statement) => self.skip,
            Stmt::Return(end) => self.value(end.value.as_deref()).then(Ways::LEAVES),
            Stmt::Raise(error) => {
                let is_skip = error.exc.as_deref().is_some_and(is_skip_error);
                let end = if is_skip { self.skip } else { Ways::LEAVES };
                self.value(error.exc.as_deref()).then(end)
            }
            Stmt::Break(_) => Ways::BREAKS,
            Stmt::Continue(_) => Ways::NONE,
            other => self.compound(other),
        }
    }

    fn compound(&mut self, statement: &Stmt) -> Ways {
        match statement {
            Stmt::If(choice) => self.choice(choice),
            Stmt::While(repeat) => self.repeated(repeat),
            Stmt::For(each) => self.each(each),
            Stmt::Try(attempt) => self.attempt(attempt),
            Stmt::With(with) => self.with(with),
            Stmt::Match(choice) => self.cases(choice),
            other => self.alone(|flow| walk_stmt(flow, other)).then(Ways::ANY),
        }
    }

    /// What stands in it runs later, wherever it is defined.
    fn function(&mut self, function: &StmtFunctionDef) -> Ways {
        let body = &function.body;
        let ways = self.stretch(true, || range_of(body), |flow| flow.block(body));
        self.functions.insert(start_of(body), ways);
        Ways::HOLDS
    }

    fn value(&mut self, value: Option<&Expr>) -> Ways {
        value.map_or(Ways::HOLDS, |value| self.ways(value))
    }

    fn choice(&mut self, choice: &StmtIf) -> Ways {
        let (conditions, bodies) = clauses(choice);
        // It holds where no condition before did.
        let mut before = Ways::HOLDS;
        let (mut asked, mut ended) = (Vec::new(), Vec::new());
        for (condition, body) in conditions.into_iter().zip(bodies) {
            let condition = condition.map_or(Ways::HOLDS, |one| self.part(before.holds(), one));
            ended.push(self.branch(before.holds() && condition.holds(), body));
            asked.push(condition);
            before = before.and(condition.opposite());
        }
        of_branches(&asked, &ended, Ways::HOLDS)
    }

    fn repeated(&mut self, repeat: &StmtWhile) -> Ways {
        let condition = self.ways(&repeat.test);
        let body = self.branch(condition.holds(), &repeat.body);
        let end = self.branch(condition.fails(), &repeat.orelse);
        condition.repeats(body, end)
    }

    fn each(&mut self, each: &StmtFor) -> Ways {
        let all = self.ways(&each.iter).then(Ways::ANY);
        let body = self.branch(all.passes(), &each.body);
        let end = self.branch(all.passes(), &each.orelse);
        all.repeats(body, end)
    }

    /// An error can end the body anywhere, and one of the handlers go on. The last block runs in any case.
    fn attempt(&mut self, attempt: &StmtTry) -> Ways {
        let body = self.block(&attempt.body);
        let without_error = body.then(self.branch(body.passes(), &attempt.orelse));
        let handled = handlers(attempt).map(|handler| self.block(handler));
        let ways = handled.fold(without_error, Ways::or_those_of);
        self.block(&attempt.finalbody).then(ways)
    }

    /// What stands at its head may catch an error, as `pytest.raises` does, and then the code goes on
    /// behind it.
    fn with(&mut self, with: &StmtWith) -> Ways {
        let head = self.alone(|flow| {
            for item in &with.items {
                flow.visit_with_item(item);
            }
        });
        let body = self.branch(head.passes(), &with.body);
        let is_certain =
            gives_up_within(with) || with.body.first().is_some_and(leaves_without_error);
        let caught = if is_certain { Ways::NONE } else { Ways::HOLDS };
        head.then(body.or_those_of(caught))
    }

    /// One of the cases is taken, or none of them.
    fn cases(&mut self, choice: &StmtMatch) -> Ways {
        let value = self.ways(&choice.subject);
        let is_complete = choice.cases.iter().any(takes_everything);
        let none = if is_complete { Ways::NONE } else { Ways::HOLDS };
        let cases = choice.cases.iter().map(|case| self.case(value, case));
        value.then(cases.fold(none, Ways::or_those_of))
    }

    /// A case whose guard does not hold is none that is taken.
    fn case(&mut self, value: Ways, case: &MatchCase) -> Ways {
        let guard = case.guard.as_deref();
        let guard = guard.map(|guard| self.part(value.passes(), guard));
        let guard = guard.unwrap_or(Ways::HOLDS);
        let body = self.branch(value.passes() && guard.holds(), &case.body);
        guard.choice(body, Ways::NONE)
    }

    fn ways(&mut self, expression: &Expr) -> Ways {
        match expression {
            Expr::BoolOp(parts) => self.joined(parts),
            Expr::UnaryOp(not) if not.op == UnaryOp::Not => self.ways(&not.operand).opposite(),
            Expr::If(choice) => self.chosen(choice),
            Expr::Named(one) => self.ways(&one.value),
            Expr::Call(call) => self.call(call, expression),
            // What stands in it runs later.
            Expr::Lambda(later) => {
                self.ways(&later.body);
                Ways::ANY
            }
            // They may run not even once.
            Expr::ListComp(_) | Expr::SetComp(_) | Expr::DictComp(_) | Expr::Generator(_) => {
                let parts = self.alone(|flow| walk_expr(flow, expression));
                parts.or_those_of(Ways::ANY)
            }
            other => {
                let parts = self.alone(|flow| walk_expr(flow, other));
                parts.then(constant(other).map_or(Ways::ANY, Ways::from))
            }
        }
    }

    fn joined(&mut self, parts: &ExprBoolOp) -> Ways {
        let (start, is_and) = match parts.op {
            BoolOp::And => (Ways::HOLDS, true),
            BoolOp::Or => (Ways::FAILS, false),
        };
        parts.values.iter().fold(start, |before, part| {
            let is_asked = if is_and {
                before.holds()
            } else {
                before.fails()
            };
            let own = self.part(is_asked, part);
            if is_and {
                before.and(own)
            } else {
                before.or(own)
            }
        })
    }

    fn chosen(&mut self, choice: &ExprIf) -> Ways {
        let condition = self.ways(&choice.test);
        let then = self.part(condition.holds(), &choice.body);
        let other = self.part(condition.fails(), &choice.orelse);
        condition.choice(then, other)
    }

    fn call(&mut self, call: &ExprCall, expression: &Expr) -> Ways {
        let parts = self.alone(|flow| walk_expr(flow, expression));
        let end = if is_skip(call) {
            self.skip
        } else if is_from(&call.func, "sys", "exit") {
            Ways::LEAVES
        } else {
            Ways::ANY
        };
        parts.then(end)
    }
}

impl Follow<TextSize> for Flow {
    fn course(&mut self) -> &mut Course<TextSize> {
        &mut self.course
    }
}

impl<'a> Visitor<'a> for Flow {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        self.next(|| places(statement), |flow| flow.statement(statement));
    }

    fn visit_expr(&mut self, expression: &'a Expr) {
        self.next(|| places(expression), |flow| flow.ways(expression));
    }
}

fn takes_everything(case: &MatchCase) -> bool {
    case.guard.is_none() && case.pattern.is_irrefutable()
}
