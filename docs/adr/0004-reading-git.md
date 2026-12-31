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

## Consequences

git has to be installed. A file that git lists but that a sparse checkout left out is an error,
because each of its tests would seem to have vanished.
