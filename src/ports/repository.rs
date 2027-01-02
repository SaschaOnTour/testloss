//! The files of the older revision and of the working tree.

use crate::domain::files::File;

/// The two trees to compare.
#[derive(Debug, Default)]
pub(crate) struct Trees {
    /// The full name of the commit the older tree belongs to.
    pub(crate) commit: String,
    /// Every path of either tree, wanted or not.
    pub(crate) paths: Vec<String>,
    pub(crate) before: Vec<File>,
    pub(crate) after: Vec<File>,
}

/// Whether the comparison has a use for a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Never,
    /// In the working tree only if it stood in the older revision too.
    IfItStoodBefore,
    Always,
}

impl Wanted {
    pub(crate) fn in_the_working_tree(self, stood_before: bool) -> bool {
        self == Self::Always || self == Self::IfItStoodBefore && stood_before
    }
}

/// Why a tree cannot be read. The text names the file or the revision and the cause.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct RepositoryError(pub(crate) String);

/// Reads the two trees.
pub(crate) trait Repository: Send + Sync {
    /// What stood in the file of this path in `revision`, if it was there. A link is followed to where it
    /// leads, if that is in the revision too. One that leads to no file is an error.
    fn file(&self, revision: &str, path: &str) -> Result<Option<Vec<u8>>, RepositoryError>;

    /// The files of `revision` and of the working tree whose path is `wanted`, and no other one is read.
    /// Uncommitted and untracked files belong to the working tree, ignored ones do not.
    fn trees(
        &self,
        revision: &str,
        wanted: &dyn Fn(&str) -> Wanted,
    ) -> Result<Trees, RepositoryError>;
}
