//! The findings and renames of a report in JSON, one line each. `tests/it` reads reports with this file too.

use serde_json::Value;

/// The findings as `kind name file:line revision before->after unit`, without what a finding does not
/// have, and the renames as `name file:line -> name file:line`.
pub(crate) fn findings_and_renames(report: &str) -> (Vec<String>, Vec<String>) {
    let renames = lines(report, "renamed", |r| {
        format!("{} -> {}", at(&r["from"]), at(&r["to"]))
    });
    (lines(report, "findings", finding), renames)
}

fn lines(report: &str, list: &str, line: impl Fn(&Value) -> String) -> Vec<String> {
    let report: Value = serde_json::from_str(report).unwrap();
    report[list].as_array().unwrap().iter().map(line).collect()
}

fn at(place: &Value) -> String {
    let name = place["name"].as_str().unwrap();
    let file = place["file"].as_str().unwrap();
    format!("{name} {file}:{}", place["line"])
}

fn finding(finding: &Value) -> String {
    let text = |key: &str| finding[key].as_str().map(str::to_owned);
    let line = finding["line"]
        .as_u64()
        .map_or(String::new(), |l| format!(":{l}"));
    let count = &finding["count"];
    let count = count["unit"]
        .as_str()
        .map(|unit| format!("{}->{} {unit}", count["before"], count["after"]));
    [
        text("kind"),
        text("name"),
        text("file").map(|file| file + &line),
        text("revision"),
        count,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}
