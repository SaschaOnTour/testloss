//! What a file is to the comparison.

use crate::domain::language::Language;

/// A call of a helper: the file it stands in and the helper's name.
pub(crate) type Call<'a> = (&'a str, &'a str);

/// Something the configuration names and that stands in neither tree. A misspelled name shows here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unused {
    Pattern(String),
    /// A helper, and the pattern of the files it was looked for in.
    Helper {
        name: String,
        pattern: String,
    },
}

/// Says of each path what its file is.
pub(crate) trait PathRules: Send + Sync {
    /// The language of a file whose functions are compared.
    fn language(&self, path: &str) -> Option<Language>;

    /// A file that is not to be read at all.
    fn is_excluded(&self, path: &str) -> bool;

    /// A snapshot a test compares with.
    fn is_snapshot(&self, path: &str) -> bool;

    /// A file the project calls test data.
    fn is_test_data(&self, path: &str) -> bool;

    /// What the configuration names in vain, given all paths and all calls of helpers in both trees.
    fn unused(&self, paths: &[String], calls: &[Call]) -> Vec<Unused>;
}

/// Knows the helpers whose calls are tests.
pub(crate) trait HelperNames: Send + Sync {
    /// The names of those that count in this file.
    fn helpers(&self, path: &str) -> Vec<&str>;
}
