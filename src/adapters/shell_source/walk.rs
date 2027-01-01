//! Walks through the syntax tree of a script and notes its functions and the calls of helpers.

use brush_parser::ast::{
    AndOrList, Command, CompoundCommand, CompoundListItem, FunctionDefinition, Pipeline, Program,
    RedirectList, SimpleCommand, Word,
};

use super::bats::Script;
use super::calls::{Definition, Site, called, replaced};
use super::commands::{compound_says, reads_a_script, simple_says};
use super::flow::{Ends, of_item, reached};
use super::own_parts::OwnParts;
use super::parts::parts;
use super::words::words;
use crate::domain::function::{Assertion, Called, Function, Ignored, LeftOut, Place, Says};

const TEST_PREFIX: &str = "test_";
const ASSERTION_PREFIX: &str = "assert";
/// The command that ends a bats test without a result.
const SKIP: &str = "skip";
const TAKEN: &str = "something else of the same name follows and takes its place";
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
        sites: Vec::new(),
        definitions: Vec::new(),
        own_parts: OwnParts::default(),
        within: Vec::new(),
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
    /// Whether something else may read what they write.
    is_read: bool,
    /// Whether they stand in a compound command, which can be a shell of its own.
    is_in_another: bool,
    ends: Ends,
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
    sites: Vec<Site>,
    /// Those of the script itself that stand under no condition.
    definitions: Vec<Definition>,
    own_parts: OwnParts,
    /// What stands in a function, and that function, as indices into the found ones.
    within: Vec<(usize, usize)>,
}

impl Walk<'_> {
    /// The functions, those left out that never run.
    fn finished(mut self) -> Vec<Function> {
        let called = called(&self.sites, &self.found);
        for (function, called) in self.found.iter_mut().zip(called) {
            if function.words.is_empty() {
                function.called = called;
            }
        }
        for index in replaced(&self.definitions, &self.sites, &self.found) {
            self.found[index].left_out = LeftOut::always(TAKEN);
        }
        // The function comes first, so what stands deeper gets what its own one got.
        for (inner, function) in self.within {
            let left_out = self.found[function].left_out.clone();
            let own = std::mem::take(&mut self.found[inner].left_out);
            self.found[inner].left_out = own.or_worse(left_out);
            if !self.found[inner].words.is_empty() {
                self.found[inner].called = self.found[function].called.clone();
            }
        }
        self.found
    }

    fn list<'l>(&mut self, items: impl IntoIterator<Item = &'l CompoundListItem>, around: Around) {
        let mut around = around;
        for item in items {
            self.and_or(&item.0, around);
            around = around.at_least(self.behind(item, around));
        }
    }

    /// How far what stands behind the item is left out.
    fn behind(&self, item: &CompoundListItem, around: Around) -> Ignored {
        let end = Some(item).filter(|item| !of_item(item, around.ends).passes());
        let end = end.filter(|_| !self.own_parts.may_run());
        end.map_or(Ignored::Never, |_| Ignored::Always)
    }

    fn and_or(&mut self, list: &AndOrList, around: Around) {
        for (pipeline, ignored) in reached(list, around.ends) {
            self.pipeline(pipeline, around.at_least(ignored));
        }
    }

    fn pipeline(&mut self, pipeline: &Pipeline, around: Around) {
        let around = Around {
            is_read: around.is_read || pipeline.seq.len() > 1,
            ..around
        };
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
            Command::Compound(command, redirects) => {
                self.compound(command, redirects.as_ref(), around);
            }
            Command::Function(function) => self.function(function, around),
        }
    }

    fn compound(
        &mut self,
        command: &CompoundCommand,
        redirects: Option<&RedirectList>,
        around: Around,
    ) {
        let around = Around {
            is_read: around.is_read || redirects.is_some(),
            is_in_another: true,
            ends: around.ends.within(command),
            ..around
        };
        self.sites.push(Site {
            within: around.function,
            said: compound_says(command, redirects),
            is_reached: !around.is_unreached(),
            is_case: false,
            reads_a_script: false,
        });
        for (list, ignored) in parts(command, around.ends) {
            self.list(&list.0, around.at_least(ignored));
        }
    }

    fn function(&mut self, definition: &FunctionDefinition, around: Around) {
        let function = self.described(definition, around.left_out());
        // `bats` gives each of its tests a name of its own.
        let is_plain = !function.has_test_attribute && !around.is_in_another;
        let is_certain = is_plain && around.ignored == Ignored::Never;
        self.definitions.extend(is_certain.then_some(Definition {
            index: self.found.len(),
            before: self.sites.len(),
        }));
        let inside = Around {
            function: Some(self.found.len()),
            ignored: Ignored::Never,
            is_read: true,
            ends: Ends {
                function: true,
                a_loop: false,
            },
            // Its body is a compound command.
            ..around
        };
        self.note(function, around);
        self.compound(&definition.body.0, definition.body.1.as_ref(), inside);
    }

    fn note(&mut self, found: Function, around: Around) {
        let index = self.found.len();
        self.within
            .extend(around.function.map(|function| (index, function)));
        self.found.push(found);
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
        let name = command.word_or_name.as_ref();
        let words = name.map_or(Vec::new(), |name| words(name, command));
        let helpers = &self.vocabulary.helpers;
        self.sites.push(Site {
            within: around.function,
            said: simple_says(command, &words, around.is_read),
            is_reached: !around.is_unreached(),
            is_case: name.is_some_and(|name| helpers.contains(&name.value.as_str())),
            reads_a_script: reads_a_script(&words),
        });
        if let Some(name) = name {
            self.named(name, &words, command, around);
        }
    }

    fn named(&mut self, name: &Word, words: &[String], command: &SimpleCommand, around: Around) {
        if around.function.is_none() {
            self.own_parts.note(words, command);
        }
        if self.vocabulary.helpers.contains(&name.value.as_str()) {
            let mut case = case(words, self.place(name), around.left_out());
            if !around.is_unreached() {
                case.called = Called::Yes;
            }
            self.note(case, around);
        }
        self.within_function(words, around);
    }

    /// Notes what the command means to the function it stands in.
    fn within_function(&mut self, words: &[String], around: Around) {
        let (name, text) = (&words[0], words.join(" "));
        let is_assertion = self.vocabulary.is_assertion(name);
        let is_skip = self.script.is_bats && name == SKIP;
        let function = around.function.and_then(|index| self.found.get_mut(index));
        let Some(function) = function else { return };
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
