//! Walks through the syntax tree of a script and notes its functions and the calls of helpers.

use std::collections::BTreeSet;

use brush_parser::ast::{
    AndOr, AndOrList, Command, CompoundCommand, CompoundListItem, FunctionDefinition, Pipeline,
    Program, SimpleCommand, Word,
};

use super::bats::Script;
use super::own_parts::OwnParts;
use super::parts::{leaves, parts};
use super::words::words;
use crate::domain::function::{Assertion, Function, Ignored, LeftOut, Place, Says};

const TEST_PREFIX: &str = "test_";
const ASSERTION_PREFIX: &str = "assert";
/// The command that ends a bats test without a result.
const SKIP: &str = "skip";
const UNREACHED: &str = "it stands behind an `exit`, or in a branch that is never taken";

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
        reached_calls: BTreeSet::new(),
        unreached_calls: BTreeSet::new(),
        own_parts: OwnParts::default(),
    };
    let lists = program.complete_commands.iter();
    walk.list(lists.flat_map(|list| &list.0), Around::default());
    walk.finished()
}

/// What the commands at hand stand in.
#[derive(Clone, Copy, Default)]
struct Around {
    /// The innermost function, as an index into the found ones.
    function: Option<usize>,
    /// Whether they run only when something holds, or never.
    ignored: Ignored,
}

impl Around {
    fn at_least(self, ignored: Ignored) -> Self {
        Self {
            ignored: self.ignored.max(ignored),
            ..self
        }
    }

    fn is_unreached(self) -> bool {
        self.ignored == Ignored::Always
    }

    /// Whether what is defined or called here ever runs.
    fn left_out(self) -> LeftOut {
        if self.is_unreached() {
            LeftOut::always(UNREACHED)
        } else {
            LeftOut::default()
        }
    }
}

struct Walk<'a> {
    file: &'a str,
    script: &'a Script<'a>,
    vocabulary: &'a Vocabulary<'a>,
    found: Vec<Function>,
    /// The commands that are called outside of functions, where the script gets and where it does not.
    reached_calls: BTreeSet<String>,
    unreached_calls: BTreeSet<String>,
    own_parts: OwnParts,
}

impl Walk<'_> {
    /// The functions, those left out that are called only where the script never gets.
    fn finished(mut self) -> Vec<Function> {
        let within = self
            .found
            .iter()
            .flat_map(|function| function.calls.clone());
        self.reached_calls.extend(within);
        let cut_off: BTreeSet<_> = self
            .unreached_calls
            .difference(&self.reached_calls)
            .collect();
        for function in &mut self.found {
            if cut_off.contains(&function.name) && function.words.is_empty() {
                function.left_out = LeftOut::always(UNREACHED);
            }
        }
        self.found
    }

    fn list<'l>(&mut self, items: impl IntoIterator<Item = &'l CompoundListItem>, around: Around) {
        let mut around = around;
        for item in items {
            self.and_or(&item.0, around);
            if leaves(&item.0) && !self.own_parts.may_run() {
                around = around.at_least(Ignored::Always);
            }
        }
    }

    fn and_or(&mut self, list: &AndOrList, around: Around) {
        self.pipeline(&list.first, around);
        for next in &list.additional {
            let (AndOr::And(next) | AndOr::Or(next)) = next;
            self.pipeline(next, around.at_least(Ignored::Sometimes));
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
            Command::Function(function) => self.function(function, around),
        }
    }

    fn compound(&mut self, command: &CompoundCommand, around: Around) {
        for (list, ignored) in parts(command) {
            self.list(&list.0, around.at_least(ignored));
        }
    }

    fn function(&mut self, definition: &FunctionDefinition, around: Around) {
        let function = self.described(definition, around.left_out());
        let inside = Around {
            function: Some(self.found.len()),
            ignored: Ignored::Never,
        };
        self.found.push(function);
        self.compound(&definition.body.0, inside);
    }

    fn described(&self, definition: &FunctionDefinition, left_out: LeftOut) -> Function {
        let name = &definition.fname.value;
        let place = self.place(&definition.fname);
        let bats_test = self.script.test(name, place.line);
        Function {
            is_test: bats_test.is_some() || name.starts_with(TEST_PREFIX),
            has_test_attribute: bats_test.is_some(),
            body: definition.body.to_string(),
            name: bats_test.unwrap_or_else(|| name.clone()),
            place,
            left_out,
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
        if around.function.is_none() {
            self.own_parts.note(&words, command);
        }
        if self.vocabulary.helpers.contains(&name.value.as_str()) {
            let case = case(&words, self.place(name), around.left_out());
            self.found.push(case);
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
            let calls = if around.is_unreached() {
                &mut self.unreached_calls
            } else {
                &mut self.reached_calls
            };
            calls.insert(name.clone());
            return;
        };
        if around.is_unreached() {
            function.idle += usize::from(is_assertion);
            return;
        }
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
    if around.ignored == Ignored::Never {
        Ignored::Always
    } else {
        Ignored::Sometimes
    }
}

/// The call of a helper. Its words are its name, so a changed call is another one.
fn case(words: &[String], place: Place, left_out: LeftOut) -> Function {
    Function {
        name: words.join(" "),
        place,
        is_test: true,
        words: words.to_vec(),
        left_out,
        ..Function::default()
    }
}
