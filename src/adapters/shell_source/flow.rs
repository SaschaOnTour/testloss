//! Which commands of a list the script gets to, as far as `true`, `false` and `exit` say it.

use brush_parser::ast::{
    AndOr, AndOrList, Command, CompoundCommand, CompoundList, CompoundListItem, Pipeline,
    SeparatorOperator, SimpleCommand,
};

use super::parts::{branches, parts, truths};
use super::words::words;
use crate::domain::choice::always_leaves;
use crate::domain::function::Ignored;

/// What the commands at hand can end.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ends {
    /// Where `return` is a mistake that `bash` passes over, unless another script reads this one.
    Script,
    Function,
}

/// What is known behind the commands so far.
#[derive(Clone, Copy, Default)]
struct Behind {
    /// Whether they succeeded, where that is certain.
    status: Option<bool>,
    /// Whether they ended the script or the function.
    has_left: bool,
}

/// The pipelines between `&&` and `||`, each with how far it is left out.
pub(super) fn reached(list: &AndOrList, ends: Ends) -> Vec<(&Pipeline, Ignored)> {
    steps(list, ends).0
}

/// Whether the script or the function ends with this item, whatever happens.
pub(super) fn leaves(item: &CompoundListItem, ends: Ends) -> bool {
    waited_for(item).is_some_and(|list| steps(list, ends).1.has_left)
}

/// Whether the commands succeed, where that is certain.
pub(super) fn status(commands: &CompoundList, ends: Ends) -> Option<bool> {
    let last = commands.0.last().and_then(waited_for);
    last.and_then(|list| steps(list, ends).1.status)
}

/// The commands of the item, unless they run in the background, where they end only themselves.
fn waited_for(CompoundListItem(list, end): &CompoundListItem) -> Option<&AndOrList> {
    matches!(end, SeparatorOperator::Sequence).then_some(list)
}

fn steps(list: &AndOrList, ends: Ends) -> (Vec<(&Pipeline, Ignored)>, Behind) {
    let mut steps = vec![(&list.first, Ignored::Never)];
    let mut behind = Behind::of(&list.first, ends);
    for (wanted, pipeline) in list.additional.iter().map(needed) {
        steps.push((pipeline, behind.leaves_out(wanted)));
        behind = behind.and(wanted, Behind::of(pipeline, ends));
    }
    (steps, behind)
}

/// The pipeline, and the status before it that it needs.
fn needed(next: &AndOr) -> (bool, &Pipeline) {
    match next {
        AndOr::And(pipeline) => (true, pipeline),
        AndOr::Or(pipeline) => (false, pipeline),
    }
}

impl Behind {
    fn of(pipeline: &Pipeline, ends: Ends) -> Self {
        // Each part of a longer one runs in a shell of its own.
        let only = pipeline.seq.first().filter(|_| pipeline.seq.len() == 1);
        let behind = only.map_or(Self::default(), |command| Self::of_command(command, ends));
        Self {
            status: behind.status.map(|status| status != pipeline.bang),
            ..behind
        }
    }

    fn of_command(command: &Command, ends: Ends) -> Self {
        match command {
            Command::Simple(command) => Self::of_simple(command, ends),
            Command::Compound(command, _) => Self::of_compound(command, ends),
            Command::Function(_) => Self::default(),
        }
    }

    fn of_simple(command: &SimpleCommand, within: Ends) -> Self {
        let name = command.word_or_name.as_ref();
        let words = name.map_or(Vec::new(), |name| words(name, command));
        Self {
            status: words.first().and_then(|name| constant(name)),
            has_left: leaves_by(&words, within),
        }
    }

    fn of_compound(command: &CompoundCommand, ends: Ends) -> Self {
        // A subshell ends only itself.
        let is_here = |command: &&CompoundCommand| !matches!(command, CompoundCommand::Subshell(_));
        let here = Some(command).filter(is_here);
        Self {
            status: None,
            has_left: here
                .is_some_and(|command| one_leaves(command, ends) || all_leave(command, ends)),
        }
    }

    /// How far a pipeline is left out that needs this status before it.
    fn leaves_out(self, wanted: bool) -> Ignored {
        match self.status {
            _ if self.has_left => Ignored::Always,
            Some(status) if status == wanted => Ignored::Never,
            Some(_) => Ignored::Always,
            None => Ignored::Sometimes,
        }
    }

    /// What is known behind a further pipeline that runs if the status so far is the wanted one.
    fn and(self, wanted: bool, next: Self) -> Self {
        match self.leaves_out(wanted) {
            Ignored::Always => self,
            Ignored::Never => next,
            // Whether it runs or not, a failure stays one behind `&&`, and a success one behind `||`.
            Ignored::Sometimes => Self {
                status: next.status.filter(|status| *status != wanted),
                has_left: false,
            },
        }
    }
}

/// Whether nothing in the same list comes after the command. `exec` puts another program in the place
/// of the script, unless it only redirects.
fn leaves_by(words: &[String], ends: Ends) -> bool {
    match words {
        [name, ..] if name == "exit" => true,
        [name, ..] if name == "return" => ends == Ends::Function,
        // `exec {log}>file` keeps the number of the open file.
        [name, first, ..] => name == "exec" && !first.starts_with('{'),
        _ => false,
    }
}

fn constant(name: &str) -> Option<bool> {
    match name {
        "true" | ":" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Whether a part that always runs ends the script.
fn one_leaves(command: &CompoundCommand, ends: Ends) -> bool {
    let parts = parts(command, ends).into_iter();
    let mut always = parts.filter(|(_, ignored)| *ignored == Ignored::Never);
    always.any(|(list, _)| ends_within(list, ends))
}

/// Whether this is an `if` of which every branch that can be taken ends the script.
fn all_leave(command: &CompoundCommand, ends: Ends) -> bool {
    let choice = branches(command);
    choice.is_some_and(|(conditions, bodies)| {
        let leaving: Vec<_> = bodies
            .into_iter()
            .map(|body| ends_within(body, ends))
            .collect();
        always_leaves(&truths(&conditions, ends), &leaving)
    })
}

fn ends_within(list: &CompoundList, ends: Ends) -> bool {
    list.0.iter().any(|item| leaves(item, ends))
}
