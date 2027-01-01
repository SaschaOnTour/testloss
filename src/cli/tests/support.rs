//! Two trees in memory and what the program says of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use super::lines::findings_and_renames;
use crate::adapters::settings::{DEFAULT_FILE, Settings};
use crate::adapters::side_by_side::SideBySide;
use crate::cli::{Failure, Format, compared, render};
use crate::domain::files::File;
use crate::domain::finding::Report;
use crate::ports::in_use::InUse;
use crate::ports::repository::{Repository, RepositoryError, Trees, Wanted};

/// The same for every run of a test: each of them has a stack that the memory of a test is not made for
/// many times over.
static THREADS: LazyLock<SideBySide> = LazyLock::new(|| SideBySide::new().unwrap());

/// A list of files: path and content.
pub(super) type Files<'a> = &'a [(&'a str, &'a str)];

/// The files of a tree, in the order of their paths as git lists them.
type Tree = BTreeMap<String, Vec<u8>>;

/// A commit and the working tree after it.
pub(super) struct Repo {
    before: Tree,
    after: Tree,
}

/// What one run of the program would leave.
pub(super) struct Run {
    pub(super) code: i32,
    pub(super) stdout: String,
    pub(super) stderr: String,
}

impl Repo {
    /// A repository whose only commit holds `files`.
    pub(super) fn new(files: Files) -> Self {
        Self::changed(files, files)
    }

    /// A repository at `before`, with `after` as its uncommitted working tree.
    pub(super) fn changed(before: Files, after: Files) -> Self {
        let [before, after] = [before, after].map(|files| {
            let files = files.iter();
            let files =
                files.map(|(path, content)| ((*path).to_owned(), content.as_bytes().to_vec()));
            files.collect()
        });
        Self { before, after }
    }

    pub(super) fn write(&mut self, path: &str, content: impl AsRef<[u8]>) {
        self.after
            .insert(path.to_owned(), content.as_ref().to_vec());
    }

    pub(super) fn commit(&mut self) {
        self.before.clone_from(&self.after);
    }

    /// Runs the program for the report as text.
    pub(super) fn run(&self) -> Run {
        self.print(Format::Text)
    }

    /// The findings, one line each.
    pub(super) fn findings(&self) -> Vec<String> {
        self.findings_and_renames().0
    }

    /// The findings and the renames, one line each.
    pub(super) fn findings_and_renames(&self) -> (Vec<String>, Vec<String>) {
        let run = self.print(Format::Json);
        assert_ne!(run.code, 2, "{}", run.stderr);
        findings_and_renames(&run.stdout)
    }

    /// The findings without the lines they stand in.
    pub(super) fn findings_without_lines(&self) -> Vec<String> {
        let findings = self.findings().into_iter();
        findings.map(|finding| without_line(&finding)).collect()
    }

    /// The renames, one line each.
    pub(super) fn renames(&self) -> Vec<String> {
        self.findings_and_renames().1
    }

    fn print(&self, format: Format) -> Run {
        let printed = self.report().and_then(|report| {
            let code = i32::from(!report.findings.is_empty());
            Ok((code, render(&report, format)?))
        });
        let (code, stdout, stderr) = match printed {
            Ok((code, stdout)) => (code, stdout, String::new()),
            Err(failure) => (2, String::new(), failure.to_string()),
        };
        Run {
            code,
            stdout,
            stderr,
        }
    }

    fn report(&self) -> Result<Report, Failure> {
        let content = self.after.get(DEFAULT_FILE);
        let text = content.map_or("", |content| std::str::from_utf8(content).unwrap());
        let settings = Settings::parse(Path::new(DEFAULT_FILE), text)?;
        let in_use = InUse {
            file: DEFAULT_FILE.to_owned(),
            path: Some(DEFAULT_FILE.to_owned()),
            content: content.cloned(),
        };
        compared(self, &*THREADS, &settings, &in_use, "HEAD")
    }
}

impl Repository for Repo {
    fn file(&self, _: &str, path: &str) -> Result<Option<Vec<u8>>, RepositoryError> {
        Ok(self.before.get(path).cloned())
    }

    fn trees(&self, _: &str, wanted: &dyn Fn(&str) -> Wanted) -> Result<Trees, RepositoryError> {
        let paths: BTreeSet<_> = self.before.keys().chain(self.after.keys()).collect();
        let files = |tree: &Tree, is_read: &dyn Fn(&str) -> bool| {
            let files = tree.iter().filter(|(path, _)| is_read(path));
            let files = files.map(|(path, content)| File {
                path: path.clone(),
                content: content.clone(),
            });
            files.collect()
        };
        Ok(Trees {
            commit: "0".repeat(40),
            paths: paths.into_iter().cloned().collect(),
            before: files(&self.before, &|path| wanted(path) != Wanted::Never),
            after: files(&self.after, &|path| {
                wanted(path).in_the_working_tree(self.before.contains_key(path))
            }),
        })
    }
}

/// Cuts the number out of `file:line`.
pub(super) fn without_line(finding: &str) -> String {
    let words = finding.split(' ').map(|word| match word.rsplit_once(':') {
        Some((file, line)) if line.parse::<usize>().is_ok() => file,
        _ => word,
    });
    words.collect::<Vec<_>>().join(" ")
}
