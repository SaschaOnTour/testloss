# 4. Both trees are read through the program git

Enforced by: `rustqual.toml` (`only_git_is_started`), `tests/it/trees.rs` (`a_run_leaves_the_repository_as_it_was`)

## Context

The older revision could be read with a library, but which files belong to the working tree is
decided by ignore files, attributes, sparse checkouts and submodules, and git's own word on that is
the one that counts.

## Decision

`git ls-tree` and one `git cat-file --batch` give the older revision, `git ls-files` the paths of
the working tree, whose files are then read from disk. `git archive` is not used, since it leaves
out what `export-ignore` marks. git runs so that it takes no locks and fetches nothing.

A linked source file is not read, since what it leads to is read by itself. The configuration is another
matter: there `git cat-file --follow-symlinks` gives what a link led to in the older revision, or a link that
a change puts in its place would hide what was configured before. A link that led to no file there is an
error, as it is in the working tree. One that leads out of the repository is pointed out in the report.

## Consequences

git has to be installed. A file that git lists but that a sparse checkout left out is an error,
because each of its tests would seem to have vanished.
