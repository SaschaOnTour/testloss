//! The parts of a compound command, and whether the script gets to them.

use std::iter::once;

use brush_parser::ast::{
    CompoundCommand, CompoundList, IfClauseCommand, WhileOrUntilClauseCommand,
};

use super::flow::{Ends, of_conditions, of_list};
use crate::domain::choice::{self, Ways};
use crate::domain::function::Ignored;

/// The commands in a compound one, and how far they are left out: a branch runs sometimes, unless its
/// condition is certain.
pub(super) fn parts(command: &CompoundCommand, ends: Ends) -> Vec<(&CompoundList, Ignored)> {
    match command {
        CompoundCommand::BraceGroup(group) => vec![(&group.list, Ignored::Never)],
        CompoundCommand::Subshell(group) => vec![(&group.list, Ignored::Never)],
        CompoundCommand::CaseClause(choice) => {
            let cases = choice.cases.iter().filter_map(|case| case.cmd.as_ref());
            cases.map(|list| (list, Ignored::Sometimes)).collect()
        }
        CompoundCommand::IfClause(choice) => choices(choice, ends),
        other => repeated(other).map_or(Vec::new(), |one| of_loop(&one, ends)),
    }
}

/// A command that runs its body again and again.
pub(super) struct Loop<'a> {
    /// What is asked before each round. A `for` has none.
    pub(super) condition: Option<Condition<'a>>,
    pub(super) body: &'a CompoundList,
}

/// The commands that are asked, and whether the body runs while they succeed or while they fail.
#[derive(Clone, Copy)]
pub(super) struct Condition<'a> {
    commands: &'a CompoundList,
    wanted: bool,
}

impl Condition<'_> {
    /// How it ends. It holds where the body runs.
    pub(super) fn ways(self, ends: Ends) -> Ways {
        let ways = of_list(self.commands, ends);
        if self.wanted { ways } else { ways.opposite() }
    }
}

pub(super) fn repeated(command: &CompoundCommand) -> Option<Loop<'_>> {
    let asked = |commands, wanted| Some(Condition { commands, wanted });
    let (condition, body) = match command {
        CompoundCommand::WhileClause(WhileOrUntilClauseCommand(condition, body, _)) => {
            (asked(condition, true), body)
        }
        CompoundCommand::UntilClause(WhileOrUntilClauseCommand(condition, body, _)) => {
            (asked(condition, false), body)
        }
        CompoundCommand::ForClause(each) => (None, &each.body),
        CompoundCommand::ArithmeticForClause(each) => (None, &each.body),
        _ => return None,
    };
    Some(Loop {
        condition,
        body: &body.list,
    })
}

/// The condition of a loop always runs. Its body runs while that has the wanted status, and sometimes
/// at best, since a `break` may end it at any place.
fn of_loop<'a>(one: &Loop<'a>, ends: Ends) -> Vec<(&'a CompoundList, Ignored)> {
    let condition = one.condition.into_iter();
    let commands = condition.map(|condition| (condition.commands, Ignored::Never));
    let ways = one.condition.map_or(Ways::ANY, |one| one.ways(ends));
    let body = (one.body, ways.leaves_out(true).max(Ignored::Sometimes));
    commands.chain(once(body)).collect()
}

/// The conditions and the branches of an `if`, each left out as far as those before it say.
fn choices(choice: &IfClauseCommand, ends: Ends) -> Vec<(&CompoundList, Ignored)> {
    let (conditions, bodies) = branches(choice);
    let left_out = choice::branches(&of_conditions(&conditions, ends)).into_iter();
    let parts = left_out.zip(conditions).zip(bodies);
    let parts = parts.flat_map(|((left_out, condition), body)| {
        let condition = condition.map(|condition| (condition, left_out.condition));
        condition.into_iter().chain(once((body, left_out.body)))
    });
    parts.collect()
}

/// The conditions of an `if`, of which an `else` has none, and what stands under each.
type Branches<'a> = (Vec<Option<&'a CompoundList>>, Vec<&'a CompoundList>);

pub(super) fn branches(choice: &IfClauseCommand) -> Branches<'_> {
    let first = once((Some(&choice.condition), &choice.then));
    let others = choice.elses.iter().flatten();
    let others = others.map(|other| (other.condition.as_ref(), &other.body));
    first.chain(others).unzip()
}
