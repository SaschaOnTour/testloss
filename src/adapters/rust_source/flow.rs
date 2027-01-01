//! Which places of a file are never reached, as far as constants, `return` and `break` say it.
//!
//! This is read from the syntax tree, which knows where an expression ends and which part of it runs
//! when. A macro holds only tokens, so what stands in one is read as far as it is made of statements or
//! expressions itself.

use proc_macro2::{LineColumn, TokenStream, TokenTree};
use quote::ToTokens;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, BinOp, Block, Expr, ExprBinary, ExprIf, ExprLit, ExprMatch, ImplItem, Item, Label, Lit,
    Local, Macro, Pat, Stmt, Token, TraitItem, UnOp,
};

use super::attributes::built;
use super::condition::condition;
use super::items::outer_attributes;
use super::vocabulary::end_of_macro;
use crate::domain::choice::Ways;
use crate::domain::condition::Condition;
use crate::domain::course::{Course, Follow};
use crate::domain::reach::Reach;

/// The places of the file that are reached and those that are not.
pub(super) fn reach(file: &syn::File) -> Reach<LineColumn> {
    let mut flow = Flow::new();
    flow.visit_file(file);
    flow.0.reach
}

/// Whether the condition holds, if that is the same in every run.
pub(super) fn truth(condition: &[TokenTree]) -> Option<bool> {
    let condition = condition.iter().cloned().collect();
    let condition = syn::parse2::<Expr>(condition).ok()?;
    Flow::new().ways(&condition).truth()
}

struct Flow(Course<LineColumn>);

impl Flow {
    fn new() -> Self {
        Self(Course::new())
    }

    /// An item runs by itself, wherever it stands.
    fn item(&mut self, item: &impl Spanned, run: impl FnOnce(&mut Self)) {
        self.stretch(true, || places(item), |flow| flow.alone(run));
    }

    fn block(&mut self, block: &Block) -> Ways {
        self.statements(&block.stmts)
    }

    fn statements(&mut self, statements: &[Stmt]) -> Ways {
        self.alone(|flow| statements.iter().for_each(|one| flow.visit_stmt(one)))
    }

    /// The block, which runs only if `is_reached`.
    fn branch(&mut self, is_reached: bool, block: &Block) -> Ways {
        self.only_if(is_reached, || places(block), |flow| flow.block(block))
    }

    /// The expression, which runs only if `is_reached`.
    fn part(&mut self, is_reached: bool, part: &Expr) -> Ways {
        self.only_if(is_reached, || places(part), |flow| flow.ways(part))
    }

    fn statement(&mut self, statement: &Stmt) -> Ways {
        let ways = match statement {
            // It is no part of what runs here.
            Stmt::Item(_) => Ways::HOLDS,
            Stmt::Local(local) => self.local(local),
            Stmt::Expr(expression, _) => self.ways(expression),
            Stmt::Macro(one) => self.macro_call(&one.mac),
        };
        if ways.passes() || is_always_built(statement) {
            ways
        } else {
            ways.or_those_of(Ways::HOLDS)
        }
    }

    fn local(&mut self, local: &Local) -> Ways {
        let Some(init) = &local.init else {
            return Ways::HOLDS;
        };
        let value = self.ways(&init.expr);
        let otherwise = init.diverge.as_ref();
        let otherwise = otherwise.map(|(_, block)| self.part(value.passes(), block));
        let matches = value.then(Ways::ANY);
        matches.choice(Ways::HOLDS, otherwise.unwrap_or(Ways::HOLDS))
    }

    fn ways(&mut self, expression: &Expr) -> Ways {
        match expression {
            Expr::Lit(ExprLit {
                lit: Lit::Bool(constant),
                ..
            }) => Ways::from(constant.value),
            Expr::Paren(inner) => self.ways(&inner.expr),
            Expr::Unary(not) if matches!(not.op, UnOp::Not(_)) => self.ways(&not.expr).opposite(),
            Expr::Binary(both) => self.both(both),
            Expr::If(choice) => self.choice(choice),
            Expr::Match(choice) => self.arms(choice),
            Expr::Macro(one) if one.mac.path.is_ident("cfg") => in_this_build(&one.mac),
            Expr::Macro(one) => self.macro_call(&one.mac),
            other => self.block_or_end(other),
        }
    }

    fn block_or_end(&mut self, expression: &Expr) -> Ways {
        match expression {
            Expr::Block(one) => may_be_left(one.label.as_ref(), self.block(&one.block)),
            Expr::Unsafe(one) => self.block(&one.block),
            Expr::Const(one) => self.block(&one.block),
            // A `?` leaves only the block.
            Expr::TryBlock(one) => self.block(&one.block).or_those_of(Ways::ANY),
            Expr::Loop(one) => self.repeated(one.label.as_ref(), Ways::HOLDS, &one.body),
            Expr::While(one) => {
                let condition = self.ways(&one.cond);
                self.repeated(one.label.as_ref(), condition, &one.body)
            }
            Expr::ForLoop(one) => {
                let each = self.ways(&one.expr).then(Ways::ANY);
                self.repeated(one.label.as_ref(), each, &one.body)
            }
            Expr::Return(one) => self.value(one.expr.as_deref()).then(Ways::LEAVES),
            Expr::Break(one) => {
                // One with a label leaves what has that label, and that may be left in any case.
                let end = one.label.as_ref().map_or(Ways::BREAKS, |_| Ways::NONE);
                self.value(one.expr.as_deref()).then(end)
            }
            Expr::Continue(_) => Ways::NONE,
            other => self.other(other),
        }
    }

    fn value(&mut self, value: Option<&Expr>) -> Ways {
        value.map_or(Ways::HOLDS, |value| self.ways(value))
    }

    /// One whose parts run one after the other.
    fn other(&mut self, expression: &Expr) -> Ways {
        let parts = self.alone(|flow| visit::visit_expr(flow, expression));
        match expression {
            // What stands in them runs later, and a `return` leaves only them.
            Expr::Closure(_) | Expr::Async(_) => Ways::ANY,
            _ => parts.then(Ways::ANY),
        }
    }

    fn both(
        &mut self,
        ExprBinary {
            left, op, right, ..
        }: &ExprBinary,
    ) -> Ways {
        let left = self.ways(left);
        match op {
            BinOp::And(_) => left.and(self.part(left.holds(), right)),
            BinOp::Or(_) => left.or(self.part(left.fails(), right)),
            _ => left.then(self.part(left.passes(), right)).then(Ways::ANY),
        }
    }

    fn choice(&mut self, choice: &ExprIf) -> Ways {
        let condition = self.ways(&choice.cond);
        let then = self.branch(condition.holds(), &choice.then_branch);
        let other = choice.else_branch.as_ref();
        let other = other.map(|(_, other)| self.part(condition.fails(), other));
        condition.choice(then, other.unwrap_or(Ways::HOLDS))
    }

    /// One of the arms is taken, and which one only the run decides.
    fn arms(&mut self, choice: &ExprMatch) -> Ways {
        let value = self.ways(&choice.expr);
        let arms = choice.arms.iter().map(|arm| self.arm(value, arm));
        value.then(arms.fold(Ways::NONE, Ways::or_those_of))
    }

    /// An arm whose guard does not hold is none that is taken.
    fn arm(&mut self, value: Ways, arm: &Arm) -> Ways {
        let guard = match &arm.pat {
            Pat::Guard(pattern) => Some(self.part(value.passes(), &pattern.guard)),
            _ => None,
        };
        let guard = guard.unwrap_or(Ways::HOLDS);
        let body = self.part(value.passes() && guard.holds(), &arm.body);
        guard.choice(body, Ways::NONE)
    }

    fn repeated(&mut self, label: Option<&Label>, condition: Ways, body: &Block) -> Ways {
        let body = self.branch(condition.holds(), body);
        may_be_left(label, condition.repeats(body, Ways::HOLDS))
    }

    fn macro_call(&mut self, one: &Macro) -> Ways {
        // What stands in it may run or not, as the message of an assertion does.
        let within = self.tokens(&one.tokens).ends_elsewhere();
        let name = one.path.segments.last();
        let end = end_of_macro(&name.map_or(String::new(), |name| name.ident.to_string()));
        end.or_those_of(within)
    }

    /// How any of what stands in a macro can end.
    fn tokens(&mut self, tokens: &TokenStream) -> Ways {
        let ways: Vec<_> = match Held::by(tokens) {
            Held::Statements(all) => vec![self.statements(&all)],
            Held::Expressions(all) => all.iter().map(|one| self.ways(one)).collect(),
            Held::Brackets(all) => all.iter().map(|one| self.tokens(one)).collect(),
        };
        ways.into_iter().fold(Ways::NONE, Ways::or_those_of)
    }
}

/// How something ends that a `break` with its label can leave from anywhere in it.
fn may_be_left(label: Option<&Label>, ways: Ways) -> Ways {
    label.map_or(ways, |_| ways.or_those_of(Ways::ANY))
}

/// Whether no `#[cfg(…)]` above the statement can take it away.
fn is_always_built(statement: &Stmt) -> bool {
    let tokens: Vec<_> = statement.to_token_stream().into_iter().collect();
    let built = Condition::All(built(&outer_attributes(&tokens)));
    built.truth_in_tests() == Some(true)
}

/// Where it begins and what stands behind it.
fn places(part: &impl Spanned) -> (LineColumn, LineColumn) {
    let span = part.span();
    (span.start(), span.end())
}

/// How a `cfg!(…)` ends.
fn in_this_build(one: &Macro) -> Ways {
    let written: Vec<_> = one.tokens.clone().into_iter().collect();
    let truth = condition(&written).truth_in_tests();
    truth.map_or(Ways::ANY, Ways::from)
}

/// What the tokens of a macro are made of, as far as they are Rust.
enum Held {
    Statements(Vec<Stmt>),
    /// Each of them is taken by itself.
    Expressions(Punctuated<Expr, Token![,]>),
    /// Neither, but the brackets among them may hold some.
    Brackets(Vec<TokenStream>),
}

impl Held {
    fn by(tokens: &TokenStream) -> Self {
        if let Ok(statements) = Block::parse_within.parse2(tokens.clone()) {
            return Self::Statements(statements);
        }
        if let Ok(expressions) = Punctuated::parse_terminated.parse2(tokens.clone()) {
            return Self::Expressions(expressions);
        }
        let brackets = tokens.clone().into_iter().filter_map(|token| match token {
            TokenTree::Group(group) => Some(group.stream()),
            _ => None,
        });
        Self::Brackets(brackets.collect())
    }
}

impl Follow<LineColumn> for Flow {
    fn course(&mut self) -> &mut Course<LineColumn> {
        &mut self.0
    }
}

impl<'ast> Visit<'ast> for Flow {
    fn visit_item(&mut self, item: &'ast Item) {
        self.item(item, |flow| visit::visit_item(flow, item));
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        self.item(item, |flow| visit::visit_impl_item(flow, item));
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        self.item(item, |flow| visit::visit_trait_item(flow, item));
    }

    fn visit_stmt(&mut self, statement: &'ast Stmt) {
        if let Stmt::Item(item) = statement {
            self.visit_item(item);
        } else {
            self.next(|| places(statement), |flow| flow.statement(statement));
        }
    }

    fn visit_expr(&mut self, expression: &'ast Expr) {
        self.next(|| places(expression), |flow| flow.ways(expression));
    }

    fn visit_macro(&mut self, one: &'ast Macro) {
        self.tokens(&one.tokens);
    }
}
