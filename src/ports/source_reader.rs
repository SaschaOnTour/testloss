//! The functions of source files.

use crate::domain::files::File;
use crate::domain::source::Source;

/// A file that does not parse as its language, with the place and the cause.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
#[error("{file}:{line}:{column}: {cause}")]
pub(crate) struct Unreadable {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) cause: String,
}

/// Reads the source files of one language.
pub(crate) trait SourceReader: Send + Sync {
    /// What the file holds.
    fn source(&self, file: &File) -> Result<Source, Unreadable>;
}

/// Reads many files with the reader of their language.
pub(crate) trait Reading: Send + Sync {
    /// What all files hold, or every file that could not be read.
    fn all(
        &self,
        reader: &dyn SourceReader,
        files: &[&File],
    ) -> Result<Vec<Source>, Vec<Unreadable>>;
}

/// All of them, or everything that could not be read (INV-8).
pub(crate) fn all_or_unreadable<T>(
    read: impl IntoIterator<Item = Result<T, Unreadable>>,
) -> Result<Vec<T>, Vec<Unreadable>> {
    let mut all = Vec::new();
    let mut unreadable = Vec::new();
    for one in read {
        match one {
            Ok(one) => all.push(one),
            Err(error) => unreadable.push(error),
        }
    }
    if unreadable.is_empty() {
        Ok(all)
    } else {
        Err(unreadable)
    }
}
