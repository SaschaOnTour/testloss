//! The content of files on disk.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::domain::files::File;
use crate::ports::repository::RepositoryError;

/// Reads those of `paths` that are regular files. A listed file that is not there is deleted, and
/// so is one whose folder is now a link, as git sees it.
pub(super) fn read(root: &Path, paths: &BTreeSet<String>) -> Result<Vec<File>, RepositoryError> {
    let linked = linked_folders(root, paths);
    let is_linked = |path: &str| Path::new(path).ancestors().any(|p| linked.contains(p));
    let mut files = Vec::with_capacity(paths.len());
    for path in paths.iter().filter(|path| !is_linked(path)).cloned() {
        match content(&root.join(&path)) {
            Ok(Some(content)) => files.push(File { path, content }),
            Ok(None) => {}
            Err(e) => return Err(RepositoryError(format!("cannot read {path}: {e}"))),
        }
    }
    Ok(files)
}

/// Those of `paths` and of their folders that are links.
fn linked_folders<'a>(root: &Path, paths: &'a BTreeSet<String>) -> BTreeSet<&'a Path> {
    let folders = paths.iter().flat_map(|path| Path::new(path).ancestors());
    let folders: BTreeSet<_> = folders.collect();
    // The last of the ancestors is empty. Joined to it, the root ends in `/` and is never a link itself.
    let is_link = |folder: &&Path| {
        let found = fs::symlink_metadata(root.join(folder));
        found.is_ok_and(|found| found.is_symlink())
    };
    folders.into_iter().filter(is_link).collect()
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
