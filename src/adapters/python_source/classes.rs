//! What the classes of a file hand on to those that have them as a base.

use std::collections::BTreeSet;
use std::iter::once;
use std::ptr;

use ruff_python_ast::{Stmt, StmtClassDef};
use ruff_text_size::{Ranged, TextSize};

use super::bound::{meant, replaced};
use super::flow::{Reached, blocks};
use super::marks::{Said, of_decorators};
use super::vocabulary::last_name;
use crate::domain::function::{Ignored, LeftOut};

/// How the name of a class begins that `pytest` collects.
const COLLECTED_PREFIX: &str = "Test";
/// What each class has as a base anyway.
const BASE_OF_ALL: &str = "object";

/// A class and what is said of it, be it above it, in it or behind it.
struct Class<'a> {
    definition: &'a StmtClassDef,
    /// Whether its name means something else in the end. Those made of it stay what they are.
    replaced: LeftOut,
    /// The names that it gives a meaning.
    binds: BTreeSet<String>,
    /// How far its marks switch its tests off.
    marks: Ignored,
    /// How far its `__test__` does, if it has one.
    of_test_variable: Option<Ignored>,
}

/// Where a class has from what stands in it, and how it runs that.
struct Line {
    /// The places of the class and of those above it, in the order in which a name is looked for.
    holders: Vec<usize>,
    run: Run,
}

/// The classes of a file, in the order in which they stand there.
struct Known<'a>(Vec<Class<'a>>);

/// The same with what each has from the others, so that it is looked up once and not for each test.
pub(super) struct Classes<'a> {
    known: Known<'a>,
    lines: Vec<Line>,
}

/// How what stands in a class runs, in itself or in one that is made of it.
#[derive(Clone, Default)]
pub(super) struct Run {
    pub(super) ignored: Ignored,
    pub(super) left_out: LeftOut,
}

impl Run {
    fn how_far(&self) -> Ignored {
        self.ignored.max(self.left_out.ignored)
    }
}

impl<'a> Classes<'a> {
    pub(super) fn of(file: &'a [Stmt], said: &Said, reached: &Reached) -> Self {
        let known = Known(classes(file, said, reached));
        let mut lines: Vec<Line> = Vec::new();
        for place in 0..known.0.len() {
            lines.push(known.line(place, &lines));
        }
        Self { known, lines }
    }

    /// How the class runs what stands in it, by its name if it has one. A test runs in each class that has it
    /// from there, so the one counts that leaves out the least.
    pub(super) fn run(&self, class: &StmtClassDef, member: Option<&str>) -> Run {
        let classes = &self.known.0;
        let Some(place) = classes
            .iter()
            .position(|one| ptr::eq(one.definition, class))
        else {
            return Run::default();
        };
        let binds = |holder: usize| member.is_some_and(|name| classes[holder].binds.contains(name));
        let has_it_from_there = |line: &&Line| {
            let mut holders = line.holders.iter();
            holders.find(|one| **one == place || binds(**one)) == Some(&place)
        };
        let runs = self.lines.iter().filter(has_it_from_there);
        let best = runs.map(|line| &line.run).min_by_key(|run| run.how_far());
        best.cloned().unwrap_or_default()
    }
}

impl Known<'_> {
    /// The one of this class, if those of the classes before it are `known`.
    fn line(&self, place: usize, known: &[Line]) -> Line {
        let holders = self.holders(place, known);
        let run = self.own_run(&holders);
        Line { holders, run }
    }

    /// How a class runs its tests: each mark of a base counts, and of `__test__` the nearest.
    fn own_run(&self, holders: &[usize]) -> Run {
        let all: Vec<_> = holders.iter().map(|place| &self.0[*place]).collect();
        // A base with this has a say in those made of it, and so in their `__test__` too.
        let is_open = |class: &Class| defines(class.definition, "__init_subclass__");
        let above = all.iter().skip(1).take_while(|base| !is_open(base));
        let mut nearest = all.iter().take(1).chain(above);
        let nearest = nearest.find_map(|class| class.of_test_variable);
        let marks = all.iter().map(|class| class.marks);
        Run {
            ignored: marks.chain(nearest).max().unwrap_or_default(),
            left_out: all
                .first()
                .map_or_else(LeftOut::default, |class| class.replaced.clone())
                .or_worse(self.uncollected(&all)),
        }
    }

    /// `pytest` collects classes by their name, if it can make one without arguments. Those with a base from
    /// elsewhere may be of `unittest`, which has rules of its own.
    fn uncollected(&self, holders: &[&Class]) -> LeftOut {
        let mut all = holders.iter().map(|class| class.definition);
        let name = holders
            .first()
            .map_or("", |class| class.definition.name.as_str());
        let has_constructor = all.clone().any(has_constructor);
        if all.any(|one| self.has_unknown_base(one)) {
            LeftOut::default()
        } else if !name.starts_with(COLLECTED_PREFIX) {
            LeftOut::always(format!(
                "pytest does not collect a class {name}, and none that it does is made of it"
            ))
        } else if has_constructor {
            LeftOut::always(format!(
                "pytest does not collect a class {name} that has a constructor"
            ))
        } else {
            LeftOut::default()
        }
    }

    /// The class itself, its bases and theirs, as far as they stand in the file, in the order in which Python
    /// looks a name up: each before its own bases, and those of one class as they are written.
    fn holders(&self, place: usize, known: &[Line]) -> Vec<usize> {
        let class = self.0[place].definition;
        let bases = bases(class).into_iter();
        let bases: Vec<_> = bases
            .filter_map(|name| self.last(name, class.start()))
            .collect();
        let of_bases = bases.iter().map(|base| known[*base].holders.clone());
        let mut open: Vec<_> = of_bases.chain(once(bases.clone())).collect();
        let mut holders = vec![place];
        while let Some(next) = next_of(&open) {
            holders.push(next);
            for order in &mut open {
                order.retain(|one| *one != next);
            }
        }
        holders
    }

    fn has_unknown_base(&self, class: &StmtClassDef) -> bool {
        let count = class.arguments.iter().flat_map(|all| &all.args).count();
        let is_known =
            |name: &&str| *name == BASE_OF_ALL || self.last(name, class.start()).is_some();
        bases(class).into_iter().filter(is_known).count() < count
    }

    /// Which class the name means before this place.
    fn last(&self, name: &str, before: TextSize) -> Option<usize> {
        self.0.iter().rposition(|class| {
            class.definition.start() < before && class.definition.name.as_str() == name
        })
    }
}

/// The first class that none of the orders has behind another one. Without any the order is none that Python
/// takes, and there is no such class.
fn next_of(open: &[Vec<usize>]) -> Option<usize> {
    let is_behind = |one: &usize| {
        let mut behind = open.iter().filter_map(|order| order.get(1..));
        behind.any(|behind| behind.contains(one))
    };
    let mut first = open.iter().filter_map(|order| order.first());
    first.find(|one| !is_behind(one)).copied()
}

/// Whether it takes a say in how it is made, be it through `@dataclass`.
fn has_constructor(class: &StmtClassDef) -> bool {
    let decorators = class.decorator_list.iter().map(|one| &one.expression);
    let decorators = decorators.map(|one| one.as_call_expr().map_or(one, |call| &call.func));
    let mut decorators = decorators.filter_map(last_name);
    defines(class, "__init__")
        || defines(class, "__new__")
        || decorators.any(|one| one == "dataclass")
}

fn defines(class: &StmtClassDef, name: &str) -> bool {
    let mut functions = class.body.iter().filter_map(Stmt::as_function_def_stmt);
    functions.any(|function| function.name.as_str() == name)
}

/// The classes of a block that the code gets to, those within them included. What is `said` around a class
/// of its name comes behind it, and so counts before what stands in it.
fn classes<'a>(body: &'a [Stmt], said: &Said, reached: &Reached) -> Vec<Class<'a>> {
    let body = body.iter().zip(replaced(body));
    let body = body.filter(|(one, _)| reached.gets_to_without_skips(one.start()));
    let classes = body.flat_map(|(statement, replaced)| {
        let Some(definition) = statement.as_class_def_stmt() else {
            let blocks = blocks(statement).into_iter();
            return blocks
                .flat_map(|(block, _)| self::classes(block, said, reached))
                .collect();
        };
        let own = Said::by(&definition.body, reached);
        let name = Some(definition.name.as_str());
        let marks = of_decorators(&definition.decorator_list);
        let class = Class {
            definition,
            replaced,
            binds: meant(&definition.body),
            marks: marks.max(own.of_marks()).max(said.of_marks_at(name)),
            of_test_variable: said
                .of_test_variable_at(name)
                .or(own.of_test_variable_at(None)),
        };
        let within = self::classes(&definition.body, &own, reached);
        once(class).chain(within).collect::<Vec<_>>()
    });
    classes.collect()
}

/// The names of its bases, as far as they are names.
fn bases(class: &StmtClassDef) -> Vec<&str> {
    let bases = class.arguments.iter().flat_map(|all| &all.args);
    // `Base[int]`
    let bases = bases.map(|base| base.as_subscript_expr().map_or(base, |base| &base.value));
    bases.filter_map(last_name).collect()
}
