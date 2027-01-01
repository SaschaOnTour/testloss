//! Turns bats into shell, as bats itself does it: line by line, so that lines count as before.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

const ENDING: &str = ".bats";
const TEST: &str = "@test";
/// Makes a function a test when it stands behind its head.
const TEST_COMMENT: &str = "# @test";

/// A script the shell parser can read.
#[derive(Debug)]
pub(super) struct Script<'a> {
    pub(super) source: Cow<'a, str>,
    pub(super) is_bats: bool,
    /// The names of the tests, by the functions that stand for them.
    names: BTreeMap<String, String>,
    /// The lines whose function is a test by a comment.
    marked: BTreeSet<usize>,
}

impl Script<'_> {
    /// The name of the test that the function of this name in this line stands for.
    pub(super) fn test(&self, function: &str, line: usize) -> Option<String> {
        let by_comment = self.marked.contains(&line).then(|| function.to_owned());
        self.names.get(function).cloned().or(by_comment)
    }
}

pub(super) fn script<'a>(path: &str, source: &'a str) -> Script<'a> {
    let mut script = Script {
        source: Cow::Borrowed(source),
        is_bats: path.ends_with(ENDING),
        names: BTreeMap::new(),
        marked: BTreeSet::new(),
    };
    if script.is_bats {
        script.source = Cow::Owned(rewritten(source, &mut script.names));
        let marked = source.lines().enumerate().filter(|(_, line)| {
            let line = line.trim_end();
            line.ends_with(TEST_COMMENT)
        });
        script.marked = marked.map(|(index, _)| index + 1).collect();
    }
    script
}

/// The source with a function for each `@test`, whose names go into `names`.
fn rewritten(source: &str, names: &mut BTreeMap<String, String>) -> String {
    let lines = source.split_inclusive('\n').enumerate();
    let lines = lines.map(|(index, line)| match head(line) {
        Some((name, rest)) => {
            let function = format!("bats_test_{}", index + 1);
            let head = format!("{function}() {{{rest}");
            names.insert(function, unquoted(name).to_owned());
            head
        }
        None => line.to_owned(),
    });
    lines.collect()
}

/// The name and what follows the brace in `@test name {`. As for bats, it is the last brace of the
/// line with a blank before it.
fn head(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix(TEST)?;
    let is_apart = |(brace, _): &(usize, &str)| rest[..*brace].ends_with(is_blank);
    let (brace, _) = rest.rmatch_indices('{').find(is_apart)?;
    let name = &rest[..brace];
    let is_name = name.starts_with(is_blank) && !name.trim().is_empty();
    is_name.then_some((name.trim(), &rest[brace + 1..]))
}

fn is_blank(sign: char) -> bool {
    matches!(sign, ' ' | '\t')
}

fn unquoted(name: &str) -> &str {
    let within = |quote| name.strip_prefix(quote)?.strip_suffix(quote);
    within('"').or_else(|| within('\'')).unwrap_or(name)
}
