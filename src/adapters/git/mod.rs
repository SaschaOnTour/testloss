//! The two trees, read with `git`.

mod blobs;
mod command;
mod listing;
mod working_tree;

#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use command::Git;

use crate::ports::repository::{Repository, RepositoryError, Trees, Wanted};

/// A repository on disk.
#[derive(Debug)]
pub(crate) struct GitRepository {
    git: Git,
    root: PathBuf,
}

impl GitRepository {
    /// The repository `directory` lies in.
    pub(crate) fn open(directory: &Path) -> Result<Self, RepositoryError> {
        let root = Git::in_directory(directory).line(&["rev-parse", "--show-toplevel"])?;
        let root = PathBuf::from(root);
        Ok(Self {
            git: Git::in_directory(&root),
            root,
        })
    }

    /// The top folder of the working tree.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    fn commit(&self, revision: &str) -> Result<String, RepositoryError> {
        let commit = format!("{revision}^{{commit}}");
        self.git
            .line(&["rev-parse", "--verify", "--end-of-options", &commit])
    }

    fn list_before(&self, commit: &str) -> Result<Vec<u8>, RepositoryError> {
        self.git
            .output(&["ls-tree", "-r", "-z", "--full-tree", commit])
    }

    fn list_after(&self) -> Result<Vec<u8>, RepositoryError> {
        self.git.full_output(&[
            "ls-files",
            "-z",
            "-t",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
    }
}

impl Repository for GitRepository {
    fn file(&self, revision: &str, path: &str) -> Result<Option<Vec<u8>>, RepositoryError> {
        let commit = self.commit(revision)?;
        let paths = listing::all_paths(&self.list_before(&commit)?, b"");
        let is_listed = paths.iter().any(|one| one == path);
        blobs::at(&self.git, &format!("{commit}:{path}"), is_listed)
    }

    fn trees(
        &self,
        revision: &str,
        wanted: &dyn Fn(&str) -> Wanted,
    ) -> Result<Trees, RepositoryError> {
        let commit = self.commit(revision)?;
        let (before, after) = (self.list_before(&commit)?, self.list_after()?);
        let blobs = listing::blobs(&before, &|path| wanted(path) != Wanted::Never)?;
        let old: BTreeSet<_> = blobs.iter().map(|blob| blob.path.as_str()).collect();
        let is_read = |path: &str| wanted(path).in_the_working_tree(old.contains(path));
        let paths = listing::working_paths(&after, &is_read)?;
        Ok(Trees {
            before: blobs::read(&self.git, blobs)?,
            after: working_tree::read(&self.root, &paths)?,
            paths: listing::all_paths(&before, &after),
            commit,
        })
    }
}

/// Reads the bytes as each of the answers of git that are taken apart here.
#[cfg(any(fuzzing, test))]
pub(crate) fn read_answers(content: &[u8]) {
    let paths = listing::working_paths(content, &|_| true);
    let blobs = listing::blobs(content, &|_| true);
    let files = blobs.and_then(|blobs| blobs::contents(blobs, content));
    std::hint::black_box((paths.is_ok(), files.is_ok()));
}
