//! The content of files of a commit.

use contracts::ensures;

use super::command::Git;
use super::listing::Blob;
use crate::domain::files::File;
use crate::ports::repository::RepositoryError;

/// Reads the blobs in one call of `git cat-file --batch`.
pub(super) fn read(git: &Git, blobs: Vec<Blob>) -> Result<Vec<File>, RepositoryError> {
    let ids = blobs.iter().flat_map(|blob| [blob.id.as_str(), "\n"]);
    let ids: String = ids.collect();
    let answer = git.answer(&["cat-file", "--batch"], &ids)?;
    contents(blobs, &answer)
}

/// What stands at a place such as `HEAD:a/b`, if it is a file. Links are followed within the commit. If the
/// path `is_listed` there, it must come to a file, unless it leads out of the commit.
pub(super) fn at(
    git: &Git,
    place: &str,
    is_listed: bool,
) -> Result<Option<Vec<u8>>, RepositoryError> {
    let answer = git.answer(
        &["cat-file", "--batch", "--follow-symlinks"],
        &format!("{place}\n"),
    )?;
    let id = answer.split(|byte| *byte == b' ').next();
    let id = String::from_utf8_lossy(id.unwrap_or_default());
    let content = first(&answer, &id).map(|(content, _)| content.to_owned());
    let leads_out = answer.starts_with(b"symlink ");
    if content.is_some() || leads_out || !is_listed {
        return Ok(content);
    }
    let cause = if answer == format!("{place} missing\n").as_bytes() {
        "missing"
    } else {
        "it is no file and leads to none"
    };
    Err(RepositoryError(format!("git cannot read {place}: {cause}")))
}

/// Takes the answer apart: for each blob a line with its size, its content and a line break.
#[ensures(ret.as_ref().map_or(old(blobs.len()), Vec::len) == old(blobs.len()))]
pub(super) fn contents(blobs: Vec<Blob>, answer: &[u8]) -> Result<Vec<File>, RepositoryError> {
    let mut rest = answer;
    let mut files = Vec::with_capacity(blobs.len());
    for blob in blobs {
        let (content, after) = first(rest, &blob.id).ok_or_else(|| missing(&blob, rest))?;
        files.push(File {
            path: blob.path,
            content: content.to_owned(),
        });
        rest = after;
    }
    Ok(files)
}

/// The first content and what follows it, if it is that of `id`.
pub(super) fn first<'a>(answer: &'a [u8], id: &str) -> Option<(&'a [u8], &'a [u8])> {
    let end = answer.iter().position(|byte| *byte == b'\n')?;
    let header = std::str::from_utf8(&answer[..end]).ok()?;
    let size: usize = header
        .strip_prefix(id)?
        .strip_prefix(" blob ")?
        .parse()
        .ok()?;
    let content = answer[end + 1..].split_at_checked(size)?;
    Some((content.0, content.1.strip_prefix(b"\n")?))
}

fn missing(blob: &Blob, answer: &[u8]) -> RepositoryError {
    let said = answer
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    let said = String::from_utf8_lossy(said);
    let Blob { path, id } = blob;
    RepositoryError(format!("git cannot read {path} (blob {id}): {said}"))
}
