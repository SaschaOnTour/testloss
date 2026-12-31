//! The languages whose tests are compared.

use serde::Serialize;

/// A language. Its functions are only ever compared with functions of the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Language {
    Rust,
    Python,
    Shell,
}
