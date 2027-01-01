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

/// Why a tree cannot be read. The text names the file or the revision and the cause.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct RepositoryError(pub(crate) String);

/// Reads the two trees.
pub(crate) trait Repository: Send + Sync {
    /// What stood in the file of this path in `revision`, if it was there. A link is no file.
    fn file(&self, revision: &str, path: &str) -> Result<Option<Vec<u8>>, RepositoryError>;

    /// The files of `revision` and of the working tree whose path is `wanted`. Uncommitted and
    /// untracked files belong to the working tree, ignored ones do not.
    fn trees(
        &self,
        revision: &str,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Trees, RepositoryError>;
}
