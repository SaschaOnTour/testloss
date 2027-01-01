//! Which commands of a list the script gets to, and how they end, as far as `true`, `false` and `exit`
//! say it.

use brush_parser::ast::{
    AndOr, AndOrList, CaseClauseCommand, Command, CompoundCommand, CompoundList, CompoundListItem,
    Pipeline, SeparatorOperator, SimpleCommand,
};

use super::parts::{Loop, branches, repeated};
use super::words::words;
use crate::domain::choice::{Ways, of_branches};
use crate::domain::function::Ignored;

/// What the commands at hand can end.
#[derive(Clone, Copy, Default)]
pub(super) struct Ends {
    /// Outside one `return` is a mistake that `bash` passes over, unless another script reads this one.
    pub(super) function: bool,
    /// Outside one `bash` passes over `break` and `continue`.
    pub(super) a_loop: bool,
}

impl Ends {
    /// What the commands in a compound one can end.
    pub(super) fn within(self, command: &CompoundCommand) -> Self {
        let a_loop = match command {
            CompoundCommand::WhileClause(_)
            | CompoundCommand::UntilClause(_)
            | CompoundCommand::ForClause(_)
            | CompoundCommand::ArithmeticForClause(_) => true,
            // It is a shell of its own.
            CompoundCommand::Subshell(_) => false,
            _ => self.a_loop,
        };
        Self { a_loop, ..self }
    }
}

/// The pipelines between `&&` and `||`, each with how far it is left out.
pub(super) fn reached(list: &AndOrList, ends: Ends) -> Vec<(&Pipeline, Ignored)> {
    steps(list, ends).0
}

/// How the commands end, one after the other.
pub(super) fn of_list(commands: &CompoundList, ends: Ends) -> Ways {
    let items = commands.0.iter().map(|item| of_item(item, ends));
    items.fold(Ways::HOLDS, Ways::then)
}

/// How the commands of the item end. In the background they end only themselves, and the script goes on
/// at once.
pub(super) fn of_item(CompoundListItem(list, end): &CompoundListItem, ends: Ends) -> Ways {
    match end {
        SeparatorOperator::Async => Ways::HOLDS,
        SeparatorOperator::Sequence => steps(list, ends).1,
    }
}

fn steps(list: &AndOrList, ends: Ends) -> (Vec<(&Pipeline, Ignored)>, Ways) {
    let mut steps = vec![(&list.first, Ignored::Never)];
    let mut behind = of_pipeline(&list.first, ends);
    for next in &list.additional {
        let (pipeline, left_out) = match next {
            AndOr::And(pipeline) => (pipeline, behind.leaves_out(true)),
            AndOr::Or(pipeline) => (pipeline, behind.leaves_out(false)),
        };
        let own = of_pipeline(pipeline, ends);
        behind = match next {
            AndOr::And(_) => behind.and(own),
            AndOr::Or(_) => behind.or(own),
        };
        steps.push((pipeline, left_out));
    }
    (steps, behind)
}

fn of_pipeline(pipeline: &Pipeline, ends: Ends) -> Ways {
    let ways = match &pipeline.seq[..] {
        [command] => of_command(command, ends),
        // Each part of a longer one runs in a shell of its own.
        _ => Ways::ANY,
    };
    if pipeline.bang { ways.opposite() } else { ways }
}

fn of_command(command: &Command, ends: Ends) -> Ways {
    match command {
        Command::Simple(command) => of_simple(command, ends),
        Command::Compound(command, _) => of_compound(command, ends),
        Command::Function(_) => Ways::HOLDS,
    }
}

fn of_compound(command: &CompoundCommand, around: Ends) -> Ways {
    let ends = around.within(command);
    match command {
        CompoundCommand::BraceGroup(group) => of_list(&group.list, ends),
        CompoundCommand::Subshell(group) => within_itself(of_list(&group.list, ends)),
        CompoundCommand::IfClause(choice) => {
            let (conditions, bodies) = branches(choice);
            let bodies: Vec<_> = bodies.iter().map(|body| of_list(body, ends)).collect();
            // One that takes no branch has succeeded.
            of_branches(&of_conditions(&conditions, ends), &bodies, Ways::HOLDS)
        }
        CompoundCommand::CaseClause(choice) => of_case(choice, ends),
        other => of_loop(other, around),
    }
}

/// One of the cases is taken, or none of them.
fn of_case(choice: &CaseClauseCommand, ends: Ends) -> Ways {
    let mut patterns = choice.cases.iter().flat_map(|case| &case.patterns);
    let none = if patterns.any(|pattern| pattern.value == "*") {
        Ways::NONE
    } else {
        Ways::HOLDS
    };
    let bodies = choice.cases.iter().map(|case| case.cmd.as_ref());
    let bodies = bodies.map(|body| body.map_or(Ways::HOLDS, |body| of_list(body, ends)));
    bodies.fold(none, Ways::or_those_of)
}

fn of_loop(command: &CompoundCommand, around: Ends) -> Ways {
    let Some(Loop { condition, body }) = repeated(command) else {
        return Ways::ANY;
    };
    let ends = around.within(command);
    let condition = condition.map_or(Ways::ANY, |condition| condition.ways(ends));
    let body = of_list(body, ends);
    // A `break` in the condition ends the loop as well.
    let asked = Ways::HOLDS.repeats(condition.ends_elsewhere(), Ways::NONE);
    let condition = condition.without(condition.ends_elsewhere());
    let ways = condition.repeats(body, Ways::ANY).or_those_of(asked);
    if ways.breaks() && !around.a_loop {
        // There is no loop further out to leave.
        let out = Ways::BREAKS.or_those_of(Ways::BREAKS_OUT);
        ways.without(out).or_those_of(Ways::ANY)
    } else {
        ways
    }
}

/// How the conditions of an `if` end. An `else` has none.
pub(super) fn of_conditions(conditions: &[Option<&CompoundList>], ends: Ends) -> Vec<Ways> {
    let conditions = conditions.iter().copied();
    let ways = conditions.map(|one| one.map_or(Ways::HOLDS, |one| of_list(one, ends)));
    ways.collect()
}

/// A subshell ends only itself, and with any status.
fn within_itself(ways: Ways) -> Ways {
    if ways.leaves() {
        ways.without(Ways::LEAVES).or_those_of(Ways::ANY)
    } else {
        ways
    }
}

fn of_simple(command: &SimpleCommand, ends: Ends) -> Ways {
    let name = command.word_or_name.as_ref();
    let words = name.map_or(Vec::new(), |name| words(name, command));
    match words.first().map(String::as_str) {
        _ if leaves_by(&words, ends) => Ways::LEAVES,
        Some("true" | ":") => Ways::HOLDS,
        Some("false") => Ways::FAILS,
        Some("break") if ends.a_loop => break_of(words.get(1).map(String::as_str)),
        // With a number it only goes on in a loop further out.
        Some("continue") if ends.a_loop => Ways::NONE,
        _ => Ways::ANY,
    }
}

/// How a `break` ends that leaves this many loops.
fn break_of(count: Option<&str>) -> Ways {
    match count {
        None | Some("1") => Ways::BREAKS,
        Some(count) if count.bytes().all(|digit| digit.is_ascii_digit()) => Ways::BREAKS_OUT,
        // What a variable holds is not known.
        Some(_) => Ways::BREAKS.or_those_of(Ways::BREAKS_OUT),
    }
}

/// Whether nothing in the same list comes after the command. `exec` puts another program in the place
/// of the script, unless it only redirects.
fn leaves_by(words: &[String], ends: Ends) -> bool {
    match words {
        [name, ..] if name == "exit" => true,
        [name, ..] if name == "return" => ends.function,
        // `exec {log}>file` keeps the number of the open file.
        [name, first, ..] => name == "exec" && !first.starts_with('{'),
        _ => false,
    }
}
