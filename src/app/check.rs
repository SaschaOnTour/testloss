//! Reads both trees, compares them and puts the report together.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::compare::{Comparison, compare};
use crate::domain::files::{self, File};
use crate::domain::finding::{Base, Compared, Counts, Finding, Read, Rename, Report, Sizes};
use crate::domain::function::Function;
use crate::domain::language::Language;
use crate::domain::source::{self, ByFile, Source};
use crate::ports::in_use::InUse;
use crate::ports::path_rules::{Loosened, PathRules, Tree, Unused};
use crate::ports::repository::{Repository, RepositoryError, Trees, Wanted};
use crate::ports::run_rules::RunRules;
use crate::ports::source_reader::{Reading, SourceReader, Unreadable};

/// What a check works with.
pub(crate) struct Check<'a> {
    pub(crate) repository: &'a dyn Repository,
    pub(crate) reading: &'a dyn Reading,
    /// One reader for each language that is compared.
    pub(crate) readers: &'a [(Language, &'a dyn SourceReader)],
    /// The rules of a test run, for each language that has some of its own.
    pub(crate) run_rules: &'a [(Language, &'a dyn RunRules)],
    pub(crate) rules: &'a dyn PathRules,
    pub(crate) in_use: &'a InUse,
    /// What stood in that file in the older revision.
    pub(crate) configured_before: Option<&'a [u8]>,
}

/// Why there is no report.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CheckError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error("{}", unreadable(.tree, .files))]
    Unreadable {
        tree: String,
        files: Vec<Unreadable>,
    },
}

fn unreadable(tree: &str, files: &[Unreadable]) -> String {
    let files: Vec<_> = files.iter().map(|file| format!("\n  {file}")).collect();
    format!("cannot read these files in {tree}:{}", files.concat())
}

/// The files of one sort in both trees.
struct Sort<'a> {
    before: Vec<&'a File>,
    after: Vec<&'a File>,
}

impl<'a> Sort<'a> {
    fn of(trees: &'a Trees, belongs: impl Fn(Tree, &str) -> bool) -> Self {
        let only = |tree, files: &'a [File]| {
            let files = files.iter();
            files.filter(|file| belongs(tree, &file.path)).collect()
        };
        Self {
            before: only(Tree::Before, &trees.before),
            after: only(Tree::After, &trees.after),
        }
    }

    fn sizes(&self) -> Sizes {
        Sizes {
            before: self.before.len(),
            after: self.after.len(),
        }
    }
}

/// What the comparison of all languages came to.
#[derive(Default)]
struct Compilation {
    languages: BTreeMap<Language, Read>,
    findings: Vec<Finding>,
    renamed: Vec<Rename>,
    /// The calls of helpers in both trees, as file and helper.
    calls: BTreeSet<(String, String)>,
}

impl Compilation {
    fn add(&mut self, language: Language, files: Sizes, comparison: Comparison) {
        let read = Read {
            files,
            functions: comparison.functions,
            tests: comparison.tests,
        };
        self.languages.insert(language, read);
        let findings = comparison.findings.into_iter();
        self.findings.extend(findings.map(|finding| Finding {
            language: Some(language),
            ..finding
        }));
        let renamed = comparison.renamed.into_iter();
        self.renamed.extend(renamed.map(|rename| Rename {
            language: Some(language),
            ..rename
        }));
    }
}

impl Check<'_> {
    /// Compares `revision` with the working tree.
    pub(crate) fn run(&self, revision: &str) -> Result<Report, CheckError> {
        let trees = self.trees(revision)?;
        let snapshots = Sort::of(&trees, |_, path| self.rules.is_snapshot(path));
        let data = Sort::of(&trees, |_, path| self.rules.is_test_data(path));
        let Compilation {
            languages,
            findings,
            renamed,
            calls,
        } = self.languages(&trees, revision)?;
        let lost_snapshots = files::snapshots(&snapshots.before, &snapshots.after);
        let lost_data = files::data(&data.before, &data.after);
        let findings = findings.into_iter().chain(lost_snapshots).chain(lost_data);
        let (findings, renamed) = (sorted(findings), sorted(renamed));
        Ok(Report {
            base: Base {
                revision: revision.to_owned(),
                commit: trees.commit.clone(),
            },
            notices: self.notices(&trees, &calls),
            counts: Counts::of(&findings, &renamed, languages.keys().copied()),
            compared: Compared {
                languages,
                snapshots: snapshots.sizes(),
                data_files: data.sizes(),
            },
            findings,
            renamed,
        })
    }

    /// Compares each language for itself, so a test in one never stands for a test in another.
    fn languages(&self, trees: &Trees, revision: &str) -> Result<Compilation, CheckError> {
        let mut all = Compilation::default();
        for (language, reader) in self.readers {
            let is_one = |tree, path: &str| self.rules.language(tree, path) == Some(*language);
            let files = Sort::of(trees, is_one);
            let read = |sort: &[&File], all: &[File], tree: &str| {
                let sources = self.reading.all(*reader, sort);
                let functions = sources.and_then(|s| self.functions(*language, s, all));
                functions.map_err(|files| CheckError::Unreadable {
                    tree: tree.to_owned(),
                    files,
                })
            };
            let before = read(&files.before, &trees.before, revision)?;
            let after = read(&files.after, &trees.after, "the working tree")?;
            all.add(*language, files.sizes(), compare(&before, &after));
            all.calls
                .extend(before.iter().chain(&after).filter_map(call));
        }
        Ok(all)
    }

    /// The functions of one tree, each with whether a test run takes its file in.
    fn functions(
        &self,
        language: Language,
        sources: Vec<Source>,
        tree: &[File],
    ) -> Result<Vec<Function>, Vec<Unreadable>> {
        let mut left_out = ByFile::new();
        for (_, rules) in self.run_rules.iter().filter(|(of, _)| *of == language) {
            let manifests = tree.iter().filter(|f| self.is_manifest(*rules, &f.path));
            left_out.extend(rules.left_out(&sources, &manifests.collect::<Vec<_>>())?);
        }
        Ok(source::functions(sources, &left_out))
    }

    fn is_manifest(&self, rules: &dyn RunRules, path: &str) -> bool {
        rules.is_manifest(path) && !self.rules.is_excluded(path)
    }

    fn trees(&self, revision: &str) -> Result<Trees, RepositoryError> {
        let is_compared = |path: &str| {
            self.rules.language(Tree::Before, path).is_some()
                || self.rules.is_snapshot(path)
                || self.rules.is_test_data(path)
                || self.in_use.path.as_deref() == Some(path)
                || self
                    .run_rules
                    .iter()
                    .any(|(_, r)| self.is_manifest(*r, path))
        };
        let wanted = |path: &str| match is_compared(path) {
            false => Wanted::Never,
            true if self.rules.is_newly_excluded(path) => Wanted::IfItStoodBefore,
            true => Wanted::Always,
        };
        self.repository.trees(revision, &wanted)
    }

    /// A change that loosens the configuration hides none of its own losses, and where it does so is said
    /// (INV-9).
    /// What it names in vain may be misspelled, and then something was not compared.
    fn notices(&self, trees: &Trees, calls: &BTreeSet<(String, String)>) -> Vec<String> {
        let calls: Vec<_> = calls
            .iter()
            .map(|(f, h)| (f.as_str(), h.as_str()))
            .collect();
        let unused = self.rules.unused(&trees.paths, &calls);
        let compared = trees.before.iter().map(|file| file.path.as_str());
        let compared = compared.filter(|path| self.in_use.path.as_deref() != Some(path));
        let loosened = self.rules.loosened(&compared.collect::<Vec<_>>(), &calls);
        changed(self.in_use, self.configured_before)
            .into_iter()
            .chain(loosened.iter().map(looser))
            .chain(unused.iter().map(in_vain))
            .collect()
    }
}

/// What is to be said of the configuration, unless it is the one of the older revision.
fn changed(in_use: &InUse, before: Option<&[u8]>) -> Option<String> {
    let InUse {
        file,
        path,
        content,
    } = in_use;
    if path.is_none() {
        return Some(format!(
            "{file} stands outside the repository, so it was not compared with the older revision"
        ));
    }
    let ending = match before {
        None => ", which has none, so it was used for both",
        Some(_) => "",
    };
    (before != content.as_deref())
        .then(|| format!("{file} is not the one of the older revision{ending}"))
}

fn looser(loosened: &Loosened) -> String {
    const ONLY: &str = "only the older configuration names";
    match loosened {
        Loosened::Name(name) => format!("{ONLY} {name}, which was looked for all the same"),
        Loosened::Pattern { pattern, files } => {
            format!("{ONLY} {pattern}, and files compared for that: {files}")
        }
        Loosened::Helper { name, files } => {
            format!("{ONLY} the helper {name}, and files compared with it: {files}")
        }
        Loosened::Excluded { pattern, files } => {
            format!("{pattern} is newly excluded, and files compared all the same: {files}")
        }
    }
}

fn in_vain(unused: &Unused) -> String {
    match unused {
        Unused::Pattern(pattern) => {
            format!("the configured pattern {pattern} matches no file in either tree")
        }
        Unused::Helper { name, pattern } => {
            format!("the configured helper {name} is called nowhere in {pattern} in either tree")
        }
    }
}

/// The file and the helper, if this is the call of one.
fn call(function: &Function) -> Option<(String, String)> {
    let helper = function.words.first()?;
    Some((function.place.file.clone(), helper.clone()))
}

fn sorted<T: Ord>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut items: Vec<_> = items.into_iter().collect();
    items.sort();
    items
}
