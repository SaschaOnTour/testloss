//! Writes each name that has a known meaning as what it means, such as `module.name`. Python runs a file
//! from top to bottom, so a name means what was last said of it, and a function sees what the file says at
//! its end.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::iter::once;

use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::visitor::transformer::{
    Transformer, walk_except_handler, walk_expr, walk_match_case, walk_stmt,
};
use ruff_python_ast::{
    ExceptHandler, Expr, Identifier, MatchCase, ModModule, Stmt, StmtClassDef, StmtFor,
    StmtFunctionDef, StmtIf, StmtMatch, StmtTry, StmtWhile, StmtWith,
};

use super::bound::Bound;
use super::flow::truth;
use super::names::Names;

pub(super) fn resolve(module: &mut ModModule) {
    resolve_scope(&mut module.body, Names::built_in());
}

/// A scope from its first statement to its last, and then the functions in it.
fn resolve_scope(body: &mut [Stmt], names: Names) {
    let scope = Scope(RefCell::new(names));
    scope.visit_body(body);
    let at_its_end = Functions(scope.0.into_inner());
    at_its_end.visit_body(body);
}

/// The functions of a scope, each with what the names around it mean when it runs.
struct Functions(Names);

impl Transformer for Functions {
    fn visit_stmt(&self, statement: &mut Stmt) {
        match statement {
            Stmt::FunctionDef(function) => {
                let mut names = self.0.clone();
                names.forget(&Bound::by_function(function));
                resolve_scope(&mut function.body, names);
            }
            other => walk_stmt(self, other),
        }
    }

    fn visit_expr(&self, _: &mut Expr) {}
}

/// What the names mean at the place that is being read. The bodies of functions are left for later.
struct Scope(RefCell<Names>);

impl Scope {
    fn here(&self) -> Names {
        self.0.borrow().clone()
    }

    fn forget(&self, names: &BTreeSet<String>) {
        self.0.borrow_mut().forget(names);
    }

    /// Takes the meaning of names that the expression binds: `(name := value)`, or a target.
    fn forget_bound_by(&self, expression: &Expr) {
        self.forget(&Bound::by(|bound| bound.visit_expr(expression)));
    }

    fn head(&self, expression: &mut Expr) {
        self.visit_expr(expression);
        self.forget_bound_by(expression);
    }

    /// What the names mean behind this, if it runs. What they mean here stays.
    fn behind(&self, run: impl FnOnce()) -> Names {
        let before = self.here();
        run();
        self.0.replace(before)
    }

    /// Where the code came here in one of these ways, in the order in which they stand.
    fn go_on_with(&self, ends: impl IntoIterator<Item = Names>) {
        if let Some(names) = ends.into_iter().reduce(Names::or) {
            self.0.replace(names);
        }
    }

    /// A statement without others in it.
    fn simple(&self, statement: &mut Stmt) {
        walk_stmt(self, statement);
        self.forget(&Bound::by(|bound| bound.visit_stmt(statement)));
        let mut names = self.0.borrow_mut();
        match statement {
            Stmt::Import(import) => import.names.iter().for_each(|one| names.import(one)),
            Stmt::ImportFrom(import) => {
                // `from . import a` names no module that is known.
                let module = import.module.as_ref().filter(|_| import.level == 0);
                let module = module.map_or("", Identifier::as_str);
                let imported = import.names.iter();
                imported.for_each(|one| names.import_from(module, one));
            }
            Stmt::Assign(one) => {
                let targets = one.targets.iter();
                targets.for_each(|target| names.assign(target, &one.value));
            }
            Stmt::AnnAssign(one) => {
                let value = one.value.iter();
                value.for_each(|value| names.assign(&one.target, value));
            }
            _ => {}
        }
    }

    /// Its decorators belong to the scope around, and its body is left for later.
    fn function(&self, function: &mut StmtFunctionDef) {
        let decorators = function.decorator_list.iter_mut();
        decorators.for_each(|decorator| self.visit_decorator(decorator));
        self.forget(&BTreeSet::from([function.name.to_string()]));
    }

    /// What a class binds is seen in its own body only, and not in its methods.
    fn class(&self, class: &mut StmtClassDef) {
        let decorators = class.decorator_list.iter_mut();
        decorators.for_each(|decorator| self.visit_decorator(decorator));
        self.behind(|| self.visit_body(&mut class.body));
        self.forget(&BTreeSet::from([class.name.to_string()]));
    }

    fn choice(&self, choice: &mut StmtIf) {
        let first = (Some(&mut *choice.test), &mut choice.body);
        let others = choice.elif_else_clauses.iter_mut();
        let others = others.map(|other| (other.test.as_mut(), &mut other.body));
        let mut ends = Vec::new();
        let mut is_over = false;
        for (condition, body) in once(first).chain(others) {
            let holds = condition.map_or(Some(true), |condition| {
                self.head(condition);
                truth(condition)
            });
            let end = self.behind(|| self.visit_body(body));
            ends.extend((!is_over && holds != Some(false)).then_some(end));
            is_over |= holds == Some(true);
        }
        let before = self.here();
        let before = (!is_over).then_some(before).into_iter();
        self.go_on_with(before.chain(ends));
    }

    fn repeated(&self, repeat: &mut StmtWhile) {
        self.head(&mut repeat.test);
        self.rounds(&mut repeat.body, &mut repeat.orelse);
    }

    fn each(&self, each: &mut StmtFor) {
        self.head(&mut each.iter);
        self.head(&mut each.target);
        self.rounds(&mut each.body, &mut each.orelse);
    }

    fn rounds(&self, body: &mut [Stmt], at_the_end: &mut [Stmt]) {
        let before = self.here();
        self.visit_body(body);
        self.go_on_with([before, self.here()]);
        let end = self.behind(|| self.visit_body(at_the_end));
        self.go_on_with([self.here(), end]);
    }

    fn with(&self, with: &mut StmtWith) {
        for item in &mut with.items {
            self.head(&mut item.context_expr);
            let target = item.optional_vars.iter_mut();
            target.for_each(|target| self.head(target));
        }
        self.visit_body(&mut with.body);
    }

    /// An error can end the body anywhere, so a handler sees what held before it or behind it.
    fn attempt(&self, attempt: &mut StmtTry) {
        let before = self.here();
        self.visit_body(&mut attempt.body);
        let without_error = self.behind(|| self.visit_body(&mut attempt.orelse));
        self.go_on_with([before, self.here()]);
        let handlers = attempt.handlers.iter_mut();
        let ends = handlers.map(|handler| self.behind(|| self.visit_except_handler(handler)));
        let ends: Vec<_> = once(without_error).chain(ends).collect();
        self.go_on_with(ends);
        self.visit_body(&mut attempt.finalbody);
    }

    fn cases(&self, choice: &mut StmtMatch) {
        self.head(&mut choice.subject);
        let cases = choice.cases.iter_mut();
        let ends = cases.map(|case| self.behind(|| self.visit_match_case(case)));
        let ends: Vec<_> = ends.collect();
        let before = self.here();
        self.go_on_with(once(before).chain(ends));
    }

    /// Writes one whose parts are written already.
    fn write(&self, expression: &mut Expr) {
        if let Some(written) = self.0.borrow().written(expression) {
            *expression = written;
        }
    }

    /// One that binds names for itself alone.
    fn with_own_names(&self, expression: &mut Expr) {
        let own = bound_for_itself(expression);
        self.behind(|| {
            self.forget(&own);
            walk_expr(self, expression);
        });
    }

    fn compound(&self, statement: &mut Stmt) {
        match statement {
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::If(choice) => self.choice(choice),
            Stmt::While(repeat) => self.repeated(repeat),
            Stmt::For(each) => self.each(each),
            Stmt::With(with) => self.with(with),
            Stmt::Try(attempt) => self.attempt(attempt),
            Stmt::Match(choice) => self.cases(choice),
            other => self.simple(other),
        }
    }
}

impl Transformer for Scope {
    fn visit_stmt(&self, statement: &mut Stmt) {
        self.compound(statement);
    }

    fn visit_except_handler(&self, handler: &mut ExceptHandler) {
        let ExceptHandler::ExceptHandler(one) = &*handler;
        self.forget(&one.name.iter().map(ToString::to_string).collect());
        walk_except_handler(self, handler);
    }

    fn visit_match_case(&self, case: &mut MatchCase) {
        self.forget(&Bound::by(|bound| bound.visit_pattern(&case.pattern)));
        walk_match_case(self, case);
    }

    fn visit_expr(&self, expression: &mut Expr) {
        match expression {
            Expr::Lambda(_)
            | Expr::ListComp(_)
            | Expr::SetComp(_)
            | Expr::DictComp(_)
            | Expr::Generator(_) => self.with_own_names(expression),
            _ => walk_expr(self, expression),
        }
        self.write(expression);
    }
}

/// The names that a `lambda` or a comprehension binds for itself alone.
fn bound_for_itself(expression: &Expr) -> BTreeSet<String> {
    let generators: &[_] = match expression {
        Expr::Lambda(lambda) => return Bound::by_lambda(lambda),
        Expr::ListComp(one) => &one.generators,
        Expr::SetComp(one) => &one.generators,
        Expr::DictComp(one) => &one.generators,
        Expr::Generator(one) => &one.generators,
        _ => return BTreeSet::new(),
    };
    Bound::by(|bound| {
        for generator in generators {
            bound.visit_expr(&generator.target);
        }
    })
}
