//! The content of files on disk.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::domain::files::File;
use crate::ports::repository::RepositoryError;

/// Reads those of `paths` that are regular files. A listed file that is not there is deleted.
pub(super) fn read(root: &Path, paths: BTreeSet<String>) -> Result<Vec<File>, RepositoryError> {
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        match content(&root.join(&path)) {
            Ok(Some(content)) => files.push(File { path, content }),
            Ok(None) => {}
            Err(e) => return Err(RepositoryError(format!("cannot read {path}: {e}"))),
        }
    }
    Ok(files)
}

fn content(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_file() => fs::read(path).map(Some),
        // A link, a submodule, or a folder in the place of a file.
        Ok(_) => Ok(None),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}
