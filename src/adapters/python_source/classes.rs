//! What the classes of a file hand on to those that have them as a base.

use std::collections::BTreeSet;
use std::iter::once;
use std::ptr;

use ruff_python_ast::{Stmt, StmtClassDef};
use ruff_text_size::{Ranged, TextSize};

use super::flow::Reached;
use super::marks::{Said, of_decorators};
use super::vocabulary::last_name;
use crate::domain::function::{Ignored, LeftOut};

/// How the name of a class begins that `pytest` collects.
const COLLECTED_PREFIX: &str = "Test";
/// What each class has as a base anyway.
const BASE_OF_ALL: &str = "object";

struct Class<'a> {
    definition: &'a StmtClassDef,
    said: Said<'a>,
}

/// The classes of a file, in the order in which they stand there.
pub(super) struct Classes<'a> {
    all: Vec<Class<'a>>,
    /// The names that classes of the file have as a base.
    bases: BTreeSet<&'a str>,
    /// Those of them whose tests run there, whatever they say themselves.
    taken_up: BTreeSet<&'a str>,
}

impl<'a> Classes<'a> {
    pub(super) fn of(file: &'a [Stmt], said: &Said, reached: &Reached) -> Self {
        let all: Vec<_> = definitions(file)
            .into_iter()
            .map(|definition| Class {
                definition,
                said: Said::by(&definition.body, reached),
            })
            .collect();
        Self {
            bases: all
                .iter()
                .flat_map(|class| bases(class.definition))
                .collect(),
            taken_up: taken_up(said, &all),
            all,
        }
    }

    /// How far the class switches its tests off: each mark of a base counts, and of `__test__` the nearest.
    pub(super) fn ignored(&self, class: &StmtClassDef, said: &Said) -> Ignored {
        let above = self.above(class);
        let marks = above
            .iter()
            .map(|base| marks(base.definition, &base.said))
            .chain(once(marks(class, said)));
        let variables = above.iter().map(|base| base.said.of_test_variable());
        let nearest = once(said.of_test_variable())
            .chain(variables)
            .flatten()
            .next();
        let is_its_own = !self.taken_up.contains(class.name.as_str());
        let nearest = nearest.filter(|_| is_its_own).unwrap_or_default();
        marks.max().unwrap_or_default().max(nearest)
    }

    /// `pytest` collects classes by their name, if it can make one without arguments. Those with a base from
    /// elsewhere may be of `unittest`, which has rules of its own.
    pub(super) fn uncollected(&self, class: &StmtClassDef) -> LeftOut {
        let name = class.name.as_str();
        let above = self.above(class);
        let mut all = above.iter().map(|base| base.definition).chain(once(class));
        let mut has_constructor = all.clone().any(has_constructor);
        if all.any(|one| self.has_unknown_base(one)) {
            has_constructor = false;
        } else if !name.starts_with(COLLECTED_PREFIX) && !self.bases.contains(name) {
            return LeftOut::always(format!(
                "pytest does not collect a class {name} that has no base"
            ));
        }
        if has_constructor {
            LeftOut::always(format!(
                "pytest does not collect a class {name} that has a constructor"
            ))
        } else {
            LeftOut::default()
        }
    }

    /// Its bases and theirs, as far as they stand in the file, the nearest first.
    fn above(&self, class: &StmtClassDef) -> Vec<&Class<'a>> {
        let mut above = self.known_bases(class);
        let mut next = 0;
        while let Some(one) = above.get(next) {
            let others = self.known_bases(one.definition).into_iter();
            let is_new = |base: &&Class| !above.iter().any(|known| ptr::eq(*known, *base));
            let others: Vec<_> = others.filter(is_new).collect();
            above.extend(others);
            next += 1;
        }
        above
    }

    fn known_bases(&self, class: &StmtClassDef) -> Vec<&Class<'a>> {
        let bases = bases(class).into_iter();
        bases
            .filter_map(|name| self.last(name, class.start()))
            .collect()
    }

    fn has_unknown_base(&self, class: &StmtClassDef) -> bool {
        let count = class.arguments.iter().flat_map(|all| &all.args).count();
        let is_known =
            |name: &&str| *name == BASE_OF_ALL || self.last(name, class.start()).is_some();
        bases(class).into_iter().filter(is_known).count() < count
    }

    /// What the name of a class means before this place.
    fn last(&self, name: &str, before: TextSize) -> Option<&Class<'a>> {
        let above = self.all.iter().rev();
        let mut above = above.filter(|class| class.definition.start() < before);
        above.find(|class| class.definition.name.as_str() == name)
    }
}

fn marks(class: &StmtClassDef, said: &Said) -> Ignored {
    of_decorators(&class.decorator_list).max(said.of_marks())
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

/// The classes of a block, those within them included.
fn definitions(body: &[Stmt]) -> Vec<&StmtClassDef> {
    let classes = body.iter().filter_map(Stmt::as_class_def_stmt);
    let with_inner = classes.flat_map(|class| once(class).chain(definitions(&class.body)));
    with_inner.collect()
}

/// The names of its bases, as far as they are names.
fn bases(class: &StmtClassDef) -> Vec<&str> {
    let bases = class.arguments.iter().flat_map(|all| &all.args);
    // `Base[int]`
    let bases = bases.map(|base| base.as_subscript_expr().map_or(base, |base| &base.value));
    bases.filter_map(last_name).collect()
}

/// The names of the classes whose tests another one takes up, be it through a third: for that one
/// `__test__ = True` is said, so that a `False` of theirs is not for it.
fn taken_up<'a>(file: &Said, classes: &[Class<'a>]) -> BTreeSet<&'a str> {
    let says_so = |class: &&Class| {
        file.holds_tests(Some(class.definition.name.as_str())) || class.said.holds_tests(None)
    };
    let mut open: Vec<_> = classes.iter().filter(says_so).collect();
    let bases_of_all: BTreeSet<_> = classes
        .iter()
        .flat_map(|one| bases(one.definition))
        .collect();
    // Such a one has a say in those that have it as a base, and so in their `__test__` too.
    let hands_on = classes
        .iter()
        .filter(|class| defines(class.definition, "__init_subclass__"));
    let hands_on = hands_on.map(|class| class.definition.name.as_str());
    let mut names: BTreeSet<_> = hands_on
        .filter(|name| bases_of_all.contains(name))
        .collect();
    while let Some(class) = open.pop() {
        for name in bases(class.definition) {
            if names.insert(name) {
                let meant = classes.iter();
                open.extend(meant.filter(|class| class.definition.name.as_str() == name));
            }
        }
    }
    names
}
