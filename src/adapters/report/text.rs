//! The report as text.

use crate::domain::contract::Weakened;
use crate::domain::finding::{
    Compared, Count, Counts, Finding, Kind, Named, NewHelper, Rename, Report, Revision, Role,
    Sizes, Unit,
};
use crate::domain::language::Language;

/// What was compared, the findings by file, the renames, and in the last line the counts.
pub(crate) fn render(report: &Report) -> String {
    let notices = report.notices.iter().map(|n| format!("note: {n}\n"));
    let findings = report.findings.iter();
    let findings = findings.map(|f| finding(f, &report.base.revision));
    [
        header(report),
        compared(&report.compared),
        notices.collect(),
        findings.collect(),
        renames(&report.renamed),
        counts(&report.counts),
    ]
    .concat()
}

fn header(report: &Report) -> String {
    let base = &report.base;
    format!(
        "{} ({}) against the working tree\n",
        base.revision, base.commit
    )
}

/// A line for each thing that was compared, so that "nothing lost" can be told from "nothing read"
/// (INV-9).
fn compared(compared: &Compared) -> String {
    let languages = compared.languages.iter();
    let languages = languages.map(|(language, read)| {
        format!(
            "  {}: {} files, {} tests, {} tests and asserting helpers together\n",
            named(*language),
            sizes(read.files),
            sizes(read.tests),
            sizes(read.functions),
        )
    });
    format!(
        "compared, and nothing else (old → new):\n{}  snapshots: {}\n  test data: {} files\n",
        languages.collect::<String>(),
        sizes(compared.snapshots),
        sizes(compared.data_files),
    )
}

fn sizes(Sizes { before, after }: Sizes) -> String {
    format!("{before} → {after}")
}

fn named(language: Language) -> &'static str {
    match language {
        Language::Rust => "Rust",
        Language::Python => "Python",
        Language::Shell => "Shell",
    }
}

fn finding(finding: &Finding, base: &str) -> String {
    let line = finding
        .line
        .map_or(String::new(), |line| format!(":{line}"));
    let old = match finding.revision {
        Revision::Old => format!(" (in {base})"),
        Revision::New => String::new(),
    };
    let name = finding.name.as_deref();
    let name = name.map_or(String::new(), |name| {
        // Of a vanished one the title says it.
        let role = finding
            .role
            .filter(|_| finding.kind != Kind::HelperVanished);
        format!("{name}{}: ", role.map_or("", self::role))
    });
    let hints: String = finding.new_helpers.iter().map(hint).collect();
    let successor = finding.perhaps_now.as_ref();
    let successor = successor.map_or(String::new(), |now| perhaps(finding.kind, now));
    let contract = finding.contract.as_ref();
    let contract = contract.map_or(String::new(), weakened);
    let because = finding.because.as_ref();
    let because = because.map_or(String::new(), |because| format!("  because: {because}\n"));
    format!(
        "\n{}{line}{old}\n  {name}{}{}\n{hints}{successor}{contract}{because}",
        finding.file,
        title(finding.kind),
        finding.count.map_or(String::new(), counted),
    )
}

/// Behind the name of what is no test.
fn role(role: Role) -> &'static str {
    match role {
        Role::Test => "",
        Role::Helper => " (helper)",
    }
}

/// The kind as it reads in a finding and in the counts.
fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::TestVanished => "test vanished",
        Kind::CaseChanged => "case changed",
        Kind::HelperVanished => "asserting helper vanished",
        Kind::TestAttributeLost => "test attribute lost",
        Kind::TestIgnored => "test ignored",
        Kind::ShouldPanicLost => "should_panic lost",
        Kind::FewerAssertions => "fewer assertions",
        Kind::WeakerAssertions => "weaker assertions",
        Kind::WeakerContract => "weaker contract",
        Kind::FewerCases => "fewer cases",
        Kind::SnapshotDeleted => "snapshot deleted",
        Kind::SnapshotChanged => "snapshot changed",
        Kind::DataDeleted => "test data deleted",
        Kind::DataShortened => "test data lost lines",
    }
}

fn counted(count: Count) -> String {
    let Count { before, after, .. } = count;
    match count.unit {
        // One test of a name that is gone needs no count.
        Unit::Tests if before == 1 => String::new(),
        Unit::Tests => format!(", {before} → {after} of this name"),
        Unit::Assertions | Unit::Cases => format!(", {before} → {after}"),
        Unit::Comparisons => format!(", {before} → {after} compare a value"),
        Unit::Lines => format!(", {after} of {before} are left"),
    }
}

fn hint(helper: &NewHelper) -> String {
    let ending = if helper.assertions == 1 { "" } else { "s" };
    let NewHelper {
        name,
        file,
        line,
        assertions,
    } = helper;
    format!("  now calls {name}, which holds {assertions} assertion{ending} ({file}:{line})\n")
}

/// What the contract asked for and what it asks for now.
fn weakened(Weakened { gone, new }: &Weakened) -> String {
    let gone = gone.iter().map(|one| format!("  gone: {one}\n"));
    let new = new.iter().map(|one| format!("  new: {one}\n"));
    gone.chain(new).collect()
}

fn perhaps(kind: Kind, Named { file, line, name }: &Named) -> String {
    let said = match kind {
        Kind::CaseChanged => "into",
        _ => "perhaps now",
    };
    format!("  {said}: {name} ({file}:{line})\n")
}

fn renames(renames: &[Rename]) -> String {
    let list = renames.iter().map(|Rename { from, to, role, .. }| {
        let (from, role) = (&from.name, self::role(*role));
        format!("  {from}{role} → {} ({}:{})\n", to.name, to.file, to.line)
    });
    let list: String = list.collect();
    match list.as_str() {
        "" => list,
        _ => format!("\nrenamed, no finding:\n{list}"),
    }
}

fn counts(counts: &Counts) -> String {
    let kinds = counts.findings.iter();
    let kinds: Vec<_> = kinds
        .map(|(kind, n)| format!("{}: {n}", title(*kind)))
        .collect();
    format!(
        "\n{} | renamed, no finding: {}\n",
        kinds.join(", "),
        counts.renamed
    )
}
