//! What the comparison reports.

use std::collections::BTreeMap;

use contracts::ensures;
use serde::Serialize;

use super::contract::Weakened;
use super::function::Function;
use super::language::Language;

/// What was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    TestVanished,
    /// The call of a helper that stands there with other words.
    CaseChanged,
    /// A function that asserts and is no test.
    HelperVanished,
    TestAttributeLost,
    TestIgnored,
    ShouldPanicLost,
    FewerAssertions,
    WeakerAssertions,
    WeakerContract,
    /// Fewer rows in a table, or fewer `#[case]`.
    FewerCases,
    SnapshotDeleted,
    SnapshotChanged,
    DataDeleted,
    DataShortened,
}

impl Kind {
    /// Every kind, so that a report can say of each how often it was found.
    pub(crate) const ALL: [Self; 14] = [
        Self::TestVanished,
        Self::CaseChanged,
        Self::HelperVanished,
        Self::TestAttributeLost,
        Self::TestIgnored,
        Self::ShouldPanicLost,
        Self::FewerAssertions,
        Self::WeakerAssertions,
        Self::WeakerContract,
        Self::FewerCases,
        Self::SnapshotDeleted,
        Self::SnapshotChanged,
        Self::DataDeleted,
        Self::DataShortened,
    ];
}

/// What a function was in the older tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    Test,
    /// A function that asserts and is no test.
    Helper,
}

impl Role {
    #[ensures(matches!(ret, Self::Test) == function.is_test)]
    pub(crate) fn of(function: &Function) -> Self {
        if function.is_test {
            Self::Test
        } else {
            Self::Helper
        }
    }
}

/// The tree a file and a line are to be looked up in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Revision {
    /// The older revision, for what is gone.
    Old,
    /// The working tree.
    New,
}

/// What a count counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Unit {
    /// Tests of the same name.
    Tests,
    Assertions,
    /// Assertions that compare a value.
    Comparisons,
    Cases,
    Lines,
}

/// How many there were and how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Count {
    pub(crate) unit: Unit,
    pub(crate) before: usize,
    pub(crate) after: usize,
}

impl Count {
    /// Whether there are fewer than there were (INV-12).
    pub(crate) fn fell(self) -> bool {
        self.after < self.before
    }
}

/// A test and where it stands.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Named {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) name: String,
}

impl From<&Function> for Named {
    fn from(function: &Function) -> Self {
        Self {
            file: function.place.file.clone(),
            line: function.place.line,
            name: function.name.clone(),
        }
    }
}

/// A function that asserts and that a test now calls and did not call before.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct NewHelper {
    pub(crate) name: String,
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) assertions: usize,
}

/// One loss. The order of the fields is the order of a report.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Finding {
    pub(crate) file: String,
    /// The line of the function's name; a file as a whole has none.
    pub(crate) line: Option<usize>,
    pub(crate) kind: Kind,
    pub(crate) revision: Revision,
    /// The language of the test or helper; a file as a whole has none.
    pub(crate) language: Option<Language>,
    /// What it is about; a file as a whole is neither.
    pub(crate) role: Option<Role>,
    /// The test or helper; a file as a whole has none.
    pub(crate) name: Option<String>,
    pub(crate) count: Option<Count>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) new_helpers: Vec<NewHelper>,
    /// What a changed case became, or a new test that holds all a vanished one asserted. That is a guess, so
    /// the finding stays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) perhaps_now: Option<Named>,
    /// What of its contract is gone and what is new in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) contract: Option<Weakened>,
    /// What a reader does not see at the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) because: Option<String>,
}

/// Whether every finding that counts something counts less than before (INV-12).
pub(crate) fn all_fell(findings: &[Finding]) -> bool {
    let mut counts = findings.iter().filter_map(|finding| finding.count);
    counts.all(Count::fell)
}

/// A test or helper that has another name now.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Rename {
    pub(crate) language: Option<Language>,
    pub(crate) role: Role,
    pub(crate) from: Named,
    pub(crate) to: Named,
}

/// How many of something each tree holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Sizes {
    pub(crate) before: usize,
    pub(crate) after: usize,
}

/// What was compared of one language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Read {
    pub(crate) files: Sizes,
    /// The functions that are tests or hold assertions.
    pub(crate) functions: Sizes,
    /// Those of them that are tests.
    pub(crate) tests: Sizes,
}

/// What was compared. Nothing else was looked at (INV-9).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Compared {
    pub(crate) languages: BTreeMap<Language, Read>,
    pub(crate) snapshots: Sizes,
    /// The files the configuration names as test data.
    pub(crate) data_files: Sizes,
}

/// The older revision, as it was asked for and what it stands for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Base {
    pub(crate) revision: String,
    pub(crate) commit: String,
}

/// How often each kind was found, zeros included (INV-9). A rename is no finding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Counts {
    pub(crate) findings: BTreeMap<Kind, usize>,
    /// The same for each language that was compared.
    pub(crate) by_language: BTreeMap<Language, BTreeMap<Kind, usize>>,
    pub(crate) renamed: usize,
}

impl Counts {
    #[ensures(ret.findings.values().sum::<usize>() == findings.len())]
    #[ensures(ret.by_language.iter().all(|(language, counts)| adds_up(counts, *language, findings)))]
    pub(crate) fn of(
        findings: &[Finding],
        renamed: &[Rename],
        languages: impl IntoIterator<Item = Language>,
    ) -> Self {
        let of_language = |language| {
            let findings = findings.iter().filter(|f| f.language == Some(language));
            (language, by_kind(findings))
        };
        Self {
            findings: by_kind(findings.iter()),
            by_language: languages.into_iter().map(of_language).collect(),
            renamed: renamed.len(),
        }
    }
}

/// Whether the counts of a language are those of its findings.
pub(super) fn adds_up(
    counts: &BTreeMap<Kind, usize>,
    language: Language,
    findings: &[Finding],
) -> bool {
    let of_language = findings.iter().filter(|f| f.language == Some(language));
    counts.values().sum::<usize>() == of_language.count()
}

fn by_kind<'a>(findings: impl Iterator<Item = &'a Finding>) -> BTreeMap<Kind, usize> {
    let mut counts: BTreeMap<_, _> = Kind::ALL.map(|kind| (kind, 0)).into();
    for finding in findings {
        *counts.entry(finding.kind).or_default() += 1;
    }
    counts
}

/// Everything one run found out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Report {
    pub(crate) base: Base,
    pub(crate) compared: Compared,
    /// What a reader has to know to trust the lists below.
    pub(crate) notices: Vec<String>,
    pub(crate) findings: Vec<Finding>,
    pub(crate) renamed: Vec<Rename>,
    pub(crate) counts: Counts,
}
