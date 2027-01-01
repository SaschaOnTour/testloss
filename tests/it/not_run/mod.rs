//! Tests that still stand there but no longer run, and assertions that no longer check anything (INV-13).

mod attributes;
mod branches;
mod called;
mod certain;
mod collected;
mod conftest;
mod crates;
mod manifest;
mod python;
mod rust;
mod shell;
mod targets;

use crate::support::{Files, Repo};

pub(super) const NONE: [&str; 0] = [];

pub(super) fn changed(before: Files, after: Files) -> Vec<String> {
    Repo::changed(before, after).findings()
}

/// The findings if the one file `path` changes.
pub(super) fn edited(path: &str, before: &str, after: &str) -> Vec<String> {
    changed(&[(path, before)], &[(path, after)])
}

/// The `because:` of the report as text.
pub(super) fn reasons(before: Files, after: Files) -> Vec<String> {
    let run = Repo::changed(before, after).run(&["--base", "HEAD"]);
    let lines = run
        .stdout
        .lines()
        .filter_map(|line| line.strip_prefix("  because: "));
    lines.map(str::to_owned).collect()
}

/// Each of the sources gives these findings.
pub(super) fn each(sources: &[&str], expected: &[&str], findings: impl Fn(&str) -> Vec<String>) {
    for source in sources {
        assert_eq!(findings(source), expected, "{source}");
    }
}
