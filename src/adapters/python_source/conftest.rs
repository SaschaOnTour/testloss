//! Which files a `conftest.py` keeps `pytest` from collecting.

use std::iter::once;
use std::mem::discriminant;

use ruff_python_ast::{Expr, Stmt};

use super::flow::blocks;
use super::parse::Module;
use super::pattern;
use super::vocabulary::last_name;
use crate::domain::function::{Ignored, LeftOut};

pub(super) const NAME: &str = "conftest.py";
const FILES: &str = "collect_ignore";
const PATTERNS: &str = "collect_ignore_glob";

/// What one conftest leaves out.
pub(super) struct Conftest {
    file: String,
    /// The folder its entries are seen from, with its slash.
    folder: String,
    entries: Vec<Entry>,
}

struct Entry {
    what: What,
    ignored: Ignored,
}

enum What {
    /// A file, or a folder with all that is in it.
    Path(String),
    Pattern(String),
}

impl Conftest {
    pub(super) fn of(module: &Module, file: &str) -> Self {
        Self {
            file: file.to_owned(),
            folder: file.strip_suffix(NAME).unwrap_or_default().to_owned(),
            entries: entries(&module.syntax.body, Ignored::Always),
        }
    }

    pub(super) fn left_out(&self, path: &str) -> LeftOut {
        let path = path.strip_prefix(&self.folder);
        let entries = path.into_iter().flat_map(|path| {
            let matching = self
                .entries
                .iter()
                .filter(move |entry| entry.what.covers(path));
            matching.map(|entry| entry.ignored)
        });
        LeftOut {
            ignored: entries.max().unwrap_or_default(),
            because: format!("{} leaves it out", self.file),
        }
    }
}

impl What {
    fn covers(&self, path: &str) -> bool {
        match self {
            Self::Path(place) => is_within(place, path),
            Self::Pattern(pattern) => pattern::covers(pattern, path),
        }
    }
}

fn is_within(place: &str, path: &str) -> bool {
    let place = pattern::plain(place);
    let mut folders = path.split('/');
    place.split('/').all(|part| folders.next() == Some(part))
}

/// The entries that these statements leave.
fn entries(body: &[Stmt], ignored: Ignored) -> Vec<Entry> {
    let mut entries = Vec::new();
    let statements = in_order(body, ignored).into_iter();
    statements.for_each(|(statement, ignored)| add(&mut entries, statement, ignored));
    entries
}

/// All statements outside functions. What stands in an `if` counts under a condition.
fn in_order(body: &[Stmt], ignored: Ignored) -> Vec<(&Stmt, Ignored)> {
    let with_blocks = body.iter().flat_map(|statement| {
        let blocks = blocks(statement).into_iter();
        let within = blocks.flat_map(move |(block, left_out)| match left_out {
            Ignored::Never => in_order(block, ignored),
            Ignored::Sometimes => in_order(block, left_out),
            Ignored::Always => Vec::new(),
        });
        once((statement, ignored)).chain(within)
    });
    with_blocks.collect()
}

fn add(entries: &mut Vec<Entry>, statement: &Stmt, ignored: Ignored) {
    let said = added(statement).and_then(|(name, value)| Some((reader_of(name)?, value)));
    let Some((read, value)) = said else {
        return;
    };
    let before = is_new_list(statement).then(|| read(String::new()));
    let before = before.iter();
    before.for_each(|one| replace(entries, one, ignored));
    let own = strings(value).into_iter().map(read);
    entries.extend(own.map(|what| Entry { what, ignored }));
}

/// What the strings of a variable of this name are.
fn reader_of(name: &str) -> Option<fn(String) -> What> {
    match name {
        FILES => Some(What::Path),
        PATTERNS => Some(What::Pattern),
        _ => None,
    }
}

/// Whether the statement drops what the variable held, instead of adding to it.
fn is_new_list(statement: &Stmt) -> bool {
    matches!(statement, Stmt::Assign(_) | Stmt::AnnAssign(_))
}

/// Takes out the entries of the same variable as `one`, or leaves them for the runs in which the new
/// ones are not set.
fn replace(entries: &mut Vec<Entry>, one: &What, ignored: Ignored) {
    let is_same = |entry: &Entry| discriminant(&entry.what) == discriminant(one);
    if ignored == Ignored::Always {
        entries.retain(|entry| !is_same(entry));
    }
    for entry in entries.iter_mut().filter(|entry| is_same(entry)) {
        entry.ignored = Ignored::Sometimes;
    }
}

/// The variable a statement gives a value or adds one to, and that value.
fn added(statement: &Stmt) -> Option<(&str, &Expr)> {
    match statement {
        Stmt::Assign(one) => Some((last_name(one.targets.first()?)?, &one.value)),
        Stmt::AnnAssign(one) => Some((last_name(&one.target)?, one.value.as_deref()?)),
        Stmt::AugAssign(one) => Some((last_name(&one.target)?, &one.value)),
        Stmt::Expr(one) => {
            let call = one.value.as_call_expr()?;
            let method = call.func.as_attribute_expr()?;
            let adds = matches!(method.attr.as_str(), "append" | "extend");
            let list = last_name(&method.value).filter(|_| adds)?;
            Some((list, call.arguments.args.first()?))
        }
        _ => None,
    }
}

fn strings(value: &Expr) -> Vec<String> {
    match value {
        Expr::StringLiteral(text) => vec![text.value.to_str().to_owned()],
        Expr::List(list) => list.elts.iter().flat_map(strings).collect(),
        Expr::Tuple(list) => list.elts.iter().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}
