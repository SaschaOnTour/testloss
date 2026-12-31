//! Walks through the syntax tree of a script and notes its functions and the calls of helpers.

use std::iter::once;

use brush_parser::ast::{
    AndOr, AndOrList, Command, CommandPrefixOrSuffixItem, CompoundCommand, CompoundList,
    FunctionDefinition, IfClauseCommand, Pipeline, Program, SimpleCommand, Word,
};

use super::bats::Script;
use crate::domain::function::{Assertion, Function, Ignored, Place, Says};

const TEST_PREFIX: &str = "test_";
const ASSERTION_PREFIX: &str = "assert";
/// The command that ends a bats test without a result.
const SKIP: &str = "skip";

/// What the commands of a script mean.
pub(super) struct Vocabulary<'a> {
    /// The commands whose calls are tests.
    pub(super) helpers: Vec<&'a str>,
    /// Commands that assert, beside the known ones.
    pub(super) assertions: &'a [String],
}

impl Vocabulary<'_> {
    fn is_assertion(&self, name: &str) -> bool {
        name.starts_with(ASSERTION_PREFIX) || self.assertions.iter().any(|a| a == name)
    }
}

/// All functions of the script and all calls of helpers, in functions or not.
pub(super) fn functions(
    program: &Program,
    file: &str,
    script: &Script,
    vocabulary: &Vocabulary,
) -> Vec<Function> {
    let mut walk = Walk {
        file,
        script,
        vocabulary,
        found: Vec::new(),
    };
    for list in &program.complete_commands {
        walk.list(list, Around::default());
    }
    walk.found
}

/// What the commands at hand stand in.
#[derive(Clone, Copy, Default)]
struct Around {
    /// The innermost function, as an index into the found ones.
    function: Option<usize>,
    /// Whether they run only when something holds.
    is_conditional: bool,
}

impl Around {
    fn conditional(self, is_conditional: bool) -> Self {
        Self {
            is_conditional: self.is_conditional || is_conditional,
            ..self
        }
    }
}

struct Walk<'a> {
    file: &'a str,
    script: &'a Script<'a>,
    vocabulary: &'a Vocabulary<'a>,
    found: Vec<Function>,
}

impl Walk<'_> {
    fn list(&mut self, list: &CompoundList, around: Around) {
        for item in &list.0 {
            self.and_or(&item.0, around);
        }
    }

    fn and_or(&mut self, list: &AndOrList, around: Around) {
        self.pipeline(&list.first, around);
        for next in &list.additional {
            let (AndOr::And(next) | AndOr::Or(next)) = next;
            self.pipeline(next, around.conditional(true));
        }
    }

    fn pipeline(&mut self, pipeline: &Pipeline, around: Around) {
        for command in &pipeline.seq {
            self.command(command, around);
        }
    }

    fn command(&mut self, command: &Command, around: Around) {
        match command {
            Command::Simple(command) => self.simple(command, around),
            Command::Compound(CompoundCommand::Coprocess(process), _) => {
                self.command(&process.body, around);
            }
            Command::Compound(command, _) => self.compound(command, around),
            Command::Function(function) => self.function(function),
        }
    }

    fn compound(&mut self, command: &CompoundCommand, around: Around) {
        for (list, is_conditional) in parts(command) {
            self.list(list, around.conditional(is_conditional));
        }
    }

    fn function(&mut self, definition: &FunctionDefinition) {
        let function = self.described(definition);
        let inside = Around {
            function: Some(self.found.len()),
            is_conditional: false,
        };
        self.found.push(function);
        self.compound(&definition.body.0, inside);
    }

    fn described(&self, definition: &FunctionDefinition) -> Function {
        let name = &definition.fname.value;
        let place = self.place(&definition.fname);
        let bats_test = self.script.test(name, place.line);
        Function {
            is_test: bats_test.is_some() || name.starts_with(TEST_PREFIX),
            has_test_attribute: bats_test.is_some(),
            body: definition.body.to_string(),
            name: bats_test.unwrap_or_else(|| name.clone()),
            place,
            ..Function::default()
        }
    }

    fn place(&self, word: &Word) -> Place {
        Place {
            file: self.file.to_owned(),
            line: word.loc.as_ref().map_or_default(|place| place.start.line),
        }
    }

    fn simple(&mut self, command: &SimpleCommand, around: Around) {
        let Some(name) = &command.word_or_name else {
            return;
        };
        let words = words(name, command);
        if self.vocabulary.helpers.contains(&name.value.as_str()) {
            self.found.push(case(&words, self.place(name)));
        }
        self.within_function(&words, around);
    }

    /// Notes what the command means to the function it stands in.
    fn within_function(&mut self, words: &[String], around: Around) {
        let (name, text) = (&words[0], words.join(" "));
        let is_assertion = self.vocabulary.is_assertion(name);
        let is_skip = self.script.is_bats && name == SKIP;
        let function = around.function.and_then(|index| self.found.get_mut(index));
        let Some(function) = function else {
            return;
        };
        function.calls.insert(name.clone());
        if is_assertion {
            let says = Says::WhatAHelperChecks;
            function.assertions.push(Assertion { text, says });
        }
        if is_skip {
            function.ignored = function.ignored.max(skipped(around));
        }
    }
}

fn skipped(around: Around) -> Ignored {
    if around.is_conditional {
        Ignored::Sometimes
    } else {
        Ignored::Always
    }
}

/// The call of a helper. Its words are its name, so a changed call is another one.
fn case(words: &[String], place: Place) -> Function {
    Function {
        name: words.join(" "),
        place,
        is_test: true,
        words: words.to_vec(),
        ..Function::default()
    }
}

/// The name of the command and its arguments as they are written, without redirections.
fn words(name: &Word, command: &SimpleCommand) -> Vec<String> {
    let behind = command.suffix.iter().flat_map(|suffix| &suffix.0);
    let arguments = behind.filter_map(|item| match item {
        CommandPrefixOrSuffixItem::Word(word)
        | CommandPrefixOrSuffixItem::AssignmentWord(_, word) => Some(word.value.clone()),
        CommandPrefixOrSuffixItem::ProcessSubstitution(..) => Some(item.to_string()),
        CommandPrefixOrSuffixItem::IoRedirect(_) => None,
    });
    once(name.value.clone()).chain(arguments).collect()
}

/// The commands in a compound one, and whether they run only when something holds.
fn parts(command: &CompoundCommand) -> Vec<(&CompoundList, bool)> {
    let (always, sometimes) = match command {
        CompoundCommand::BraceGroup(group) => (Some(&group.list), Vec::new()),
        CompoundCommand::Subshell(group) => (Some(&group.list), Vec::new()),
        CompoundCommand::ForClause(each) => (None, vec![&each.body.list]),
        CompoundCommand::ArithmeticForClause(each) => (None, vec![&each.body.list]),
        CompoundCommand::WhileClause(repeat) | CompoundCommand::UntilClause(repeat) => {
            (Some(&repeat.0), vec![&repeat.1.list])
        }
        CompoundCommand::IfClause(choice) => (Some(&choice.condition), branches(choice)),
        CompoundCommand::CaseClause(choice) => {
            let cases = choice.cases.iter().filter_map(|case| case.cmd.as_ref());
            (None, cases.collect())
        }
        CompoundCommand::Arithmetic(_)
        | CompoundCommand::Coprocess(_)
        | CompoundCommand::ExtendedTest(_) => (None, Vec::new()),
    };
    let always = always.into_iter().map(|list| (list, false));
    let sometimes = sometimes.into_iter().map(|list| (list, true));
    always.chain(sometimes).collect()
}

/// What stands behind the first condition.
fn branches(choice: &IfClauseCommand) -> Vec<&CompoundList> {
    let others = choice.elses.iter().flatten();
    let others = others.flat_map(|other| other.condition.iter().chain([&other.body]));
    once(&choice.then).chain(others).collect()
}
