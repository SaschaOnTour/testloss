//! The lists `git` prints: which files a tree holds.

use std::borrow::Cow;
use std::collections::BTreeSet;

use crate::ports::repository::RepositoryError;

/// A file of a commit.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Blob {
    pub(super) id: String,
    pub(super) path: String,
}

/// The wanted regular files of `ls-tree -r -z`; links and submodules are none.
pub(super) fn blobs(
    list: &[u8],
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<Blob>, RepositoryError> {
    let mut blobs = Vec::new();
    for entry in entries(list) {
        let (head, path) = split_once(entry, b'\t').ok_or_else(|| unexpected(entry))?;
        let head = String::from_utf8_lossy(head);
        let [mode, _, id] = head.split(' ').collect::<Vec<_>>()[..] else {
            return Err(unexpected(entry));
        };
        let path = path_of(path, wanted)?;
        blobs.extend(path.filter(|_| mode.starts_with("100")).map(|path| Blob {
            id: id.to_owned(),
            path,
        }));
    }
    Ok(blobs)
}

/// The wanted paths of `ls-files -z -t`. A path in a merge conflict is listed more than once.
pub(super) fn working_paths(
    list: &[u8],
    wanted: &dyn Fn(&str) -> bool,
) -> Result<BTreeSet<String>, RepositoryError> {
    let mut paths = BTreeSet::new();
    for entry in entries(list) {
        let (tag, path) = split_once(entry, b' ').ok_or_else(|| unexpected(entry))?;
        let Some(path) = path_of(path, wanted)? else {
            continue;
        };
        // It is not on disk, so each of its tests would seem to have vanished.
        if tag == b"S" {
            return Err(RepositoryError(format!(
                "{path} is left out by a sparse checkout; run in a full one"
            )));
        }
        paths.insert(path);
    }
    Ok(paths)
}

/// Every path of both lists, wanted or not, readable or not.
pub(super) fn all_paths(before: &[u8], after: &[u8]) -> Vec<String> {
    let before = entries(before).filter_map(|entry| split_once(entry, b'\t'));
    let after = entries(after).filter_map(|entry| split_once(entry, b' '));
    let paths = before.chain(after).map(|(_, path)| path);
    let paths: BTreeSet<_> = paths.map(String::from_utf8_lossy).collect();
    paths.into_iter().map(Cow::into_owned).collect()
}

fn entries(list: &[u8]) -> impl Iterator<Item = &[u8]> {
    list.split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
}

fn split_once(entry: &[u8], at: u8) -> Option<(&[u8], &[u8])> {
    let index = entry.iter().position(|byte| *byte == at)?;
    Some((&entry[..index], &entry[index + 1..]))
}

/// The path if it is wanted.
fn path_of(path: &[u8], wanted: &dyn Fn(&str) -> bool) -> Result<Option<String>, RepositoryError> {
    let shown = String::from_utf8_lossy(path);
    if !wanted(&shown) {
        return Ok(None);
    }
    match std::str::from_utf8(path) {
        Ok(path) => Ok(Some(path.to_owned())),
        Err(e) => Err(RepositoryError(format!(
            "the path {shown} is no UTF-8: {e}"
        ))),
    }
}

fn unexpected(entry: &[u8]) -> RepositoryError {
    let entry = String::from_utf8_lossy(entry);
    RepositoryError(format!("git listed a file in an unknown form: {entry}"))
}
