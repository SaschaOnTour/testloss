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

/// What a change of the configuration takes out of it. It is compared all the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Loosened {
    /// An attribute or an assertion that only the older configuration names.
    Name(String),
    /// A pattern that only the older one has, and how many files are compared for it alone.
    Pattern { pattern: String, files: usize },
    /// A helper that only the older one names, and in how many files it is called.
    Helper { name: String, files: usize },
    /// A pattern that excludes files which the older one did not, and how many.
    Excluded { pattern: String, files: usize },
}

/// Which of the two trees a file stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tree {
    Before,
    After,
}

/// Says of each path what its file is.
pub(crate) trait PathRules: Send + Sync {
    /// The language of a file whose functions are compared. A change can turn a file from one into another.
    /// Whether it has one at all is the same in both trees.
    fn language(&self, tree: Tree, path: &str) -> Option<Language>;

    /// A file that is not to be read at all.
    fn is_excluded(&self, path: &str) -> bool;

    /// A file that is not to be read if the older revision does not have it. Otherwise it may have lost
    /// something since.
    fn is_newly_excluded(&self, path: &str) -> bool;

    /// A snapshot a test compares with.
    fn is_snapshot(&self, path: &str) -> bool;

    /// A file the project calls test data.
    fn is_test_data(&self, path: &str) -> bool;

    /// What the configuration names in vain, given all paths and all calls of helpers in both trees.
    fn unused(&self, paths: &[String], calls: &[Call]) -> Vec<Unused>;

    /// Where the configuration takes in less than that of the older revision, given the files of that one
    /// which are compared, and all calls of helpers in both trees.
    fn loosened(&self, paths: &[&str], calls: &[Call]) -> Vec<Loosened>;
}

/// Knows the helpers whose calls are tests.
pub(crate) trait HelperNames: Send + Sync {
    /// The names of those that count in this file.
    fn helpers(&self, path: &str) -> Vec<&str>;
}
