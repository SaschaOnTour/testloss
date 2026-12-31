//! The parts of a compound command, and whether the script gets to them.

use std::iter::once;

use brush_parser::ast::{
    AndOrList, Command, CompoundCommand, CompoundList, IfClauseCommand, SimpleCommand,
};

use crate::domain::function::Ignored;

/// The commands that nothing in the same list comes after.
const LEAVING: [&str; 2] = ["exit", "return"];

/// Whether the script or the function ends with this list of commands, whatever happens.
pub(super) fn leaves(list: &AndOrList) -> bool {
    alone(list).is_some_and(|command| {
        let name = command.word_or_name.as_ref();
        name.is_some_and(|name| LEAVING.contains(&name.value.as_str()))
    })
}

/// The one simple command the list consists of.
fn alone(list: &AndOrList) -> Option<&SimpleCommand> {
    match &list.first.seq[..] {
        [Command::Simple(command)] if list.additional.is_empty() => Some(command),
        _ => None,
    }
}

/// The commands in a compound one, and how far they are left out: a branch runs sometimes, and never
/// if its condition is `false`.
pub(super) fn parts(command: &CompoundCommand) -> Vec<(&CompoundList, Ignored)> {
    match command {
        CompoundCommand::BraceGroup(group) => vec![(&group.list, Ignored::Never)],
        CompoundCommand::Subshell(group) => vec![(&group.list, Ignored::Never)],
        CompoundCommand::ForClause(each) => vec![(&each.body.list, Ignored::Sometimes)],
        CompoundCommand::ArithmeticForClause(each) => vec![(&each.body.list, Ignored::Sometimes)],
        CompoundCommand::WhileClause(repeat) => {
            conditional(&repeat.0, &repeat.1.list, under(&repeat.0)).collect()
        }
        CompoundCommand::UntilClause(repeat) => {
            conditional(&repeat.0, &repeat.1.list, Ignored::Sometimes).collect()
        }
        CompoundCommand::IfClause(choice) => branches(choice),
        CompoundCommand::CaseClause(choice) => {
            let cases = choice.cases.iter().filter_map(|case| case.cmd.as_ref());
            cases.map(|list| (list, Ignored::Sometimes)).collect()
        }
        CompoundCommand::Arithmetic(_)
        | CompoundCommand::Coprocess(_)
        | CompoundCommand::ExtendedTest(_) => Vec::new(),
    }
}

/// A condition always runs, and what stands under it as `ignored` says.
fn conditional<'a>(
    condition: &'a CompoundList,
    body: &'a CompoundList,
    ignored: Ignored,
) -> impl Iterator<Item = (&'a CompoundList, Ignored)> {
    once((condition, Ignored::Never)).chain(once((body, ignored)))
}

fn branches(choice: &IfClauseCommand) -> Vec<(&CompoundList, Ignored)> {
    let first = conditional(&choice.condition, &choice.then, under(&choice.condition));
    let others = choice.elses.iter().flatten();
    let others = others.flat_map(|other| {
        let condition = other.condition.iter();
        condition.chain(once(&other.body))
    });
    let others = others.map(|list| (list, Ignored::Sometimes));
    first.chain(others).collect()
}

fn under(condition: &CompoundList) -> Ignored {
    let only = match &condition.0[..] {
        [item] => alone(&item.0),
        _ => None,
    };
    let name = only.and_then(|command| command.word_or_name.as_ref());
    if name.is_some_and(|name| name.value == "false") {
        Ignored::Always
    } else {
        Ignored::Sometimes
    }
}
