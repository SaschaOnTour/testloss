//! The functions of source files.

use crate::domain::files::File;
use crate::domain::function::Function;

/// A file that does not parse as its language, with the place and the cause.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
#[error("{file}:{line}:{column}: {cause}")]
pub(crate) struct Unreadable {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) cause: String,
}

/// Finds the functions in the source text of one language.
pub(crate) trait SourceReader: Send + Sync {
    /// All functions of the file.
    fn functions(&self, file: &File) -> Result<Vec<Function>, Unreadable>;
}

/// Reads many files with the reader of their language.
pub(crate) trait Reading: Send + Sync {
    /// All functions of all files, or every file that could not be read.
    fn all(
        &self,
        reader: &dyn SourceReader,
        files: &[&File],
    ) -> Result<Vec<Function>, Vec<Unreadable>>;
}
