//! The report as JSON.

use serde::Serialize;

use crate::domain::finding::Report;

/// Raised with every change a reader of the older form would misread.
const SCHEMA: u32 = 1;

#[derive(Serialize)]
struct Document<'a> {
    schema: u32,
    #[serde(flatten)]
    report: &'a Report,
}

/// One JSON document, ending in a line break.
pub(crate) fn render(report: &Report) -> Result<String, serde_json::Error> {
    let document = Document {
        schema: SCHEMA,
        report,
    };
    serde_json::to_string_pretty(&document).map(|text| text + "\n")
}
