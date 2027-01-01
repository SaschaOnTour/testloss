//! The parts of a compound command, and whether the script gets to them.

use std::iter::once;

use brush_parser::ast::{CompoundCommand, CompoundList, DoGroupCommand, WhileOrUntilClauseCommand};

use super::flow::{Ends, status};
use crate::domain::choice;
use crate::domain::function::Ignored;

/// The commands in a compound one, and how far they are left out: a branch runs sometimes, unless its
/// condition is a constant.
pub(super) fn parts(command: &CompoundCommand, ends: Ends) -> Vec<(&CompoundList, Ignored)> {
    match command {
        CompoundCommand::WhileClause(WhileOrUntilClauseCommand(condition, body, _)) => {
            repeated(condition, body, status(condition, ends))
        }
        CompoundCommand::UntilClause(WhileOrUntilClauseCommand(condition, body, _)) => repeated(
            condition,
            body,
            status(condition, ends).map(|status| !status),
        ),
        CompoundCommand::IfClause(_) => choices(command, ends),
        other => without_condition(other),
    }
}

fn without_condition(command: &CompoundCommand) -> Vec<(&CompoundList, Ignored)> {
    match command {
        CompoundCommand::BraceGroup(group) => vec![(&group.list, Ignored::Never)],
        CompoundCommand::Subshell(group) => vec![(&group.list, Ignored::Never)],
        CompoundCommand::ForClause(each) => vec![(&each.body.list, Ignored::Sometimes)],
        CompoundCommand::ArithmeticForClause(each) => vec![(&each.body.list, Ignored::Sometimes)],
        CompoundCommand::CaseClause(choice) => {
            let cases = choice.cases.iter().filter_map(|case| case.cmd.as_ref());
            cases.map(|list| (list, Ignored::Sometimes)).collect()
        }
        _ => Vec::new(),
    }
}

/// The condition of a loop always runs. Its body runs sometimes at best, since a `break` may end it at
/// any place, and never if it is certain that the condition does not hold.
fn repeated<'a>(
    condition: &'a CompoundList,
    body: &'a DoGroupCommand,
    holds: Option<bool>,
) -> Vec<(&'a CompoundList, Ignored)> {
    let left_out = choice::branches(&[holds]).into_iter();
    let bodies = left_out.map(|branch| (&body.list, branch.body.max(Ignored::Sometimes)));
    once((condition, Ignored::Never)).chain(bodies).collect()
}

/// The conditions and the branches of an `if`, each left out as far as those before it say.
fn choices(command: &CompoundCommand, ends: Ends) -> Vec<(&CompoundList, Ignored)> {
    let (conditions, bodies) = branches(command).unwrap_or_default();
    let left_out = choice::branches(&truths(&conditions, ends)).into_iter();
    let parts = left_out.zip(conditions).zip(bodies);
    let parts = parts.flat_map(|((left_out, condition), body)| {
        let condition = condition.map(|condition| (condition, left_out.condition));
        condition.into_iter().chain(once((body, left_out.body)))
    });
    parts.collect()
}

/// The conditions of an `if`, of which an `else` has none, and what stands under each.
type Branches<'a> = (Vec<Option<&'a CompoundList>>, Vec<&'a CompoundList>);

pub(super) fn branches(command: &CompoundCommand) -> Option<Branches<'_>> {
    let CompoundCommand::IfClause(choice) = command else {
        return None;
    };
    let first = once((Some(&choice.condition), &choice.then));
    let others = choice.elses.iter().flatten();
    let others = others.map(|other| (other.condition.as_ref(), &other.body));
    Some(first.chain(others).unzip())
}

pub(super) fn truths(conditions: &[Option<&CompoundList>], ends: Ends) -> Vec<Option<bool>> {
    let truth = |condition: Option<&CompoundList>| {
        condition.map_or(Some(true), |condition| status(condition, ends))
    };
    conditions.iter().copied().map(truth).collect()
}
