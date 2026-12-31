//! Which files a `conftest.py` keeps `pytest` from collecting.

use std::iter::once;

use ruff_python_ast::{Expr, Stmt};

use super::marks::nested;
use super::parse::Module;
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
            entries: entries(&module.parsed.syntax().body, Ignored::Always),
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
            Self::Pattern(pattern) => fits(pattern, path),
        }
    }
}

fn is_within(place: &str, path: &str) -> bool {
    let rest = path.strip_prefix(place);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// `*` stands for any text, a `/` included, and `?` for any character.
fn fits(pattern: &str, path: &str) -> bool {
    let path: Vec<_> = path.chars().collect();
    // Of each beginning of the path, by its length, whether the pattern so far fits it.
    let mut fitting: Vec<_> = once(true).chain(path.iter().map(|_| false)).collect();
    for wanted in pattern.chars() {
        if wanted == '*' {
            let mut is_behind = false;
            for fits in &mut fitting {
                is_behind |= *fits;
                *fits = is_behind;
            }
        } else {
            let next = path.iter().zip(&fitting);
            let next = next.map(|(found, fits)| *fits && (wanted == '?' || wanted == *found));
            fitting = once(false).chain(next).collect();
        }
    }
    fitting.last() == Some(&true)
}

/// The entries that these statements add. Those in an `if` count under a condition.
fn entries(body: &[Stmt], ignored: Ignored) -> Vec<Entry> {
    let of_statement = |statement| {
        let inner = nested(statement).into_iter();
        let inner = inner.flat_map(|body| entries(body, Ignored::Sometimes));
        let own = own(statement).into_iter();
        inner
            .chain(own.map(|what| Entry { what, ignored }))
            .collect::<Vec<_>>()
    };
    body.iter().flat_map(of_statement).collect()
}

fn own(statement: &Stmt) -> Vec<What> {
    match added(statement) {
        Some((FILES, value)) => strings(value).into_iter().map(What::Path).collect(),
        Some((PATTERNS, value)) => strings(value).into_iter().map(What::Pattern).collect(),
        _ => Vec::new(),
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
