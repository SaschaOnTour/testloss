//! Changes made at random: every loss is reported, and nothing else is (INV-1 to INV-5, INV-12, INV-13).

mod condition;
mod contracts;
mod dialects;
mod drawn;
mod joined;
mod marks;
mod runs;

use std::collections::BTreeMap;

use proptest::prelude::*;

use dialects::{BATS, CALLS, PYTHON, RUST, SETTINGS};
use drawn::{Change, change};

use super::support::{Repo, without_line};

const FILES: usize = 3;

/// A test, as every language can write it down.
#[derive(Clone, Debug)]
struct Test {
    /// Unlike the name it is the test's own, and so are its assertions.
    id: usize,
    name: String,
    file: usize,
    should_panic: bool,
    stopped: Stopped,
    has_attribute: bool,
    /// Of each assertion, whether it compares a value.
    assertions: Vec<bool>,
    /// The rows of a table in its body, if the language's tables are read.
    cases: usize,
    /// Whether it goes to another file beside what else happens to it.
    is_moved_too: bool,
}

/// What keeps a test from checking anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stopped {
    No,
    ByMark,
    ByReturn,
}

/// How one language writes tests down.
struct Dialect {
    files: [&'static str; FILES],
    /// A file that only the older tree holds.
    plain_file: &'static str,
    /// The fates a test can have there. It is spared the others.
    fates: fn(&Test, Fate) -> bool,
    /// The name as the report shows it.
    shown: fn(&Test) -> String,
    /// A function of this name that checks nothing, if the language has any. A test that is renamed
    /// gets its name.
    plain: fn(name: &str) -> String,
    /// Whether tests of one name differ in anything but their place. If not, it is open which of
    /// them is gone.
    has_bodies: bool,
    /// The test as code. The noise is what a reader has to see through (INV-4, INV-7).
    code: fn(&Test, noise: bool) -> String,
}

/// What happens to a test between the two revisions.
#[derive(Clone, Copy, Debug)]
enum Fate {
    Kept,
    Moved,
    Renamed,
    Deleted,
    Weakened,
    Shortened,
    WithFewerCases,
    LeftEarly,
    Ignored,
    WithoutAttribute,
    WithoutShouldPanic,
}

/// Applies the fate and says which finding it has to give, without its count of tests.
fn apply(test: &Test, fate: Fate) -> (Option<Test>, Option<String>) {
    let mut new = test.clone();
    let comparisons = |test: &Test| test.assertions.iter().filter(|c| **c).count();
    let finding = match fate {
        Fate::Kept => None,
        Fate::Moved => {
            new.file = (test.file + 1) % FILES;
            None
        }
        Fate::Renamed => {
            new.name = format!("renamed_{}", test.id);
            None
        }
        Fate::Deleted => return (None, Some("test_vanished".to_owned())),
        Fate::Weakened => {
            let comparison = new.assertions.iter_mut().find(|compares| **compares);
            comparison.map(|compares| {
                *compares = false;
                format!(
                    "{}->{} comparisons",
                    comparisons(test),
                    comparisons(test) - 1
                )
            })
        }
        Fate::Shortened => {
            new.assertions.pop();
            let before = test.assertions.len();
            Some(format!("{before}->{} assertions", before - 1))
        }
        Fate::WithFewerCases => {
            new.cases -= 1;
            Some(format!("{}->{} cases", test.cases, new.cases))
        }
        Fate::LeftEarly => {
            new.stopped = Stopped::ByReturn;
            Some(format!("{}->0 assertions", test.assertions.len()))
        }
        Fate::Ignored => {
            new.stopped = Stopped::ByMark;
            (test.stopped == Stopped::No).then(|| "test_ignored".to_owned())
        }
        Fate::WithoutAttribute => {
            new.has_attribute = false;
            Some("test_attribute_lost".to_owned())
        }
        Fate::WithoutShouldPanic => {
            new.should_panic = false;
            test.should_panic.then(|| "should_panic_lost".to_owned())
        }
    };
    (Some(new), finding)
}

impl Dialect {
    /// The findings as the program prints them, without lines.
    fn expected(&self, changed: &[(Test, Option<Test>, Option<String>)]) -> Vec<String> {
        let count = |tests: &mut dyn Iterator<Item = &Test>, name: &str| {
            let counted = tests.filter(|test| test.name == name && test.has_attribute);
            counted.count()
        };
        let mut findings = Vec::new();
        for (old, new, finding) in changed {
            let Some(finding) = finding else { continue };
            let file = new.as_ref().map_or(old.file, |new| new.file);
            let place = format!("{} {}", (self.shown)(old), self.files[file]);
            findings.push(match finding.split_once(' ') {
                Some((_, "comparisons")) => format!("weaker_assertions {place} new {finding}"),
                Some((_, "cases")) => format!("fewer_cases {place} new {finding}"),
                Some(_) => format!("fewer_assertions {place} new {finding}"),
                None if finding == "test_vanished" => {
                    let before = count(&mut changed.iter().map(|(old, ..)| old), &old.name);
                    let after = changed.iter().filter_map(|(_, new, _)| new.as_ref());
                    let after = count(&mut after.into_iter(), &old.name);
                    format!("{finding} {place} old {before}->{after} tests")
                }
                None => format!("{finding} {place} new"),
            });
        }
        findings
    }

    /// The findings in one order, and without the file if it cannot be known.
    fn comparable(&self, findings: impl IntoIterator<Item = String>) -> Vec<String> {
        let without_file = |finding: String| {
            let files = self.files.iter().filter(|_| !self.has_bodies);
            let finding = files.fold(finding, |finding, file| finding.replace(file, ""));
            // Calls are all alike here, so one that was added can be what a deleted one became.
            if self.has_bodies {
                finding
            } else {
                finding.replace("case_changed", "test_vanished")
            }
        };
        let mut findings: Vec<_> = findings.into_iter().map(without_file).collect();
        findings.sort();
        findings
    }

    /// The files that hold the tests.
    fn files(&self, tests: &[Test], noise: bool) -> Vec<(&'static str, String)> {
        let mut files: BTreeMap<_, _> = [("testloss.toml", SETTINGS.to_owned())].into();
        for test in tests {
            *files.entry(self.files[test.file]).or_default() += &(self.code)(test, noise);
        }
        // A test may be moved into a file that was not there, and leave one behind that is empty.
        files.into_iter().collect()
    }

    /// Lets the test meet its fate, and one that is alone with its name move as well: of several of a
    /// name it is open which is which once both the file and the body are other ones.
    fn meet(&self, test: &Test, fate: Fate, all: &[Test]) -> (Option<Test>, Option<String>) {
        let fate = if (self.fates)(test, fate) {
            fate
        } else {
            Fate::Kept
        };
        let (mut new, finding) = apply(test, fate);
        let is_alone = all.iter().filter(|other| other.name == test.name).count() == 1;
        if let Some(new) = new.as_mut().filter(|_| test.is_moved_too && is_alone) {
            new.file = (test.file + 1) % FILES;
        }
        (new, finding)
    }

    /// The renames as the program lists them, without lines.
    fn renames(&self, changed: &[(Test, Option<Test>, Option<String>)]) -> Vec<String> {
        let place = |test: &Test| format!("{} {}", (self.shown)(test), self.files[test.file]);
        let renamed = changed.iter().filter_map(|(old, new, _)| {
            let new = new.as_ref().filter(|new| new.name != old.name)?;
            Some(format!("{} -> {}", place(old), place(new)))
        });
        let mut renamed: Vec<_> = renamed.collect();
        renamed.sort();
        renamed
    }

    fn check(&self, change: Change) -> Result<(), TestCaseError> {
        let changed = change.before.iter().zip(change.fates);
        let changed: Vec<_> = changed
            .map(|(test, fate)| {
                let (new, finding) = self.meet(test, fate, &change.before);
                (test.clone(), new, finding)
            })
            .collect();
        let still_there = changed.iter().filter_map(|(_, new, _)| new.as_ref());
        let mut after: Vec<_> = still_there.clone().chain(&change.added).cloned().collect();
        if change.turn {
            after.reverse();
        }
        let mut old = self.files(&change.before, false);
        let new_names = still_there
            .clone()
            .filter(|new| new.name.starts_with("renamed"));
        let plain = new_names.map(|new| (self.plain)(&new.name));
        old.extend([(self.plain_file, plain.collect::<String>())]);
        let new = self.files(&after, true);
        let repo = Repo::changed(&as_files(&old), &as_files(&new));
        let (found, renames) = repo.findings_and_renames();
        let found = found.iter().map(|finding| without_line(finding));
        prop_assert_eq!(
            self.comparable(found),
            self.comparable(self.expected(&changed))
        );
        let mut renames: Vec<_> = renames.iter().map(|rename| without_line(rename)).collect();
        renames.sort();
        prop_assert_eq!(renames, self.renames(&changed));
        Ok(())
    }
}

fn as_files<'a>(rendered: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    rendered
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect()
}

/// Each case is a repository of its own, so here there are few of them. CI asks for more through
/// `PROPTEST_CASES`.
fn config() -> ProptestConfig {
    const HERE: u32 = 64;
    let asked = std::env::var_os("PROPTEST_CASES").is_some();
    let default = ProptestConfig::default();
    ProptestConfig {
        cases: if asked { default.cases } else { HERE },
        failure_persistence: None,
        ..default
    }
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn every_loss_in_rust_is_reported_and_nothing_else(change in change()) {
        RUST.check(change)?;
    }

    #[test]
    fn every_loss_in_python_is_reported_and_nothing_else(change in change()) {
        PYTHON.check(change)?;
    }

    #[test]
    fn every_loss_in_bats_is_reported_and_nothing_else(change in change()) {
        BATS.check(change)?;
    }

    #[test]
    fn every_lost_call_of_a_helper_is_reported_and_nothing_else(change in change()) {
        CALLS.check(change)?;
    }
}
