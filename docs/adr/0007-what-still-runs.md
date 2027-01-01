# 7. A test that no longer runs is reported like one that is gone

Enforced by: `src/cli/tests/not_run/targets.rs` (`a_file_that_no_mod_takes_in_any_more_does_not_run`), `src/domain/source.rs` (`taken_in`), `rustqual.toml` (`configuration_format_only_in_its_adapter`)

## Context

A first version compared what stands in the files. Of seventeen ways to silence a test without
deleting it, such as `#[cfg(false)]`, a `mod` line taken out, a `return` before the assertion or
`assert_eq!(1, 1)`, it saw one. These are the ways a change goes wrong unnoticed: when a file that
has grown too long is split, the new file is there and the `mod` line is easily forgotten.

## Decision

What stands there but does not run or check is no longer counted as if it did:

- **A test that never runs** is ignored, and one that runs under a condition is ignored sometimes.
  That covers `cfg`, files that no crate takes in, targets that `Cargo.toml` switches off, names that
  a later definition takes in Python, `conftest.py`, and what stands behind an `exit` in shell.
- **An assertion that is not reached, or that compares constants,** is not counted. The finding
  says how many of them are there.

A reader hands over the files that a file takes in, and `RunRules` say which files a run begins at.
The domain follows them, since that is the same for every language. Where nothing says what is built,
because no `Cargo.toml` with a package is above the file, nothing is reported.

`Cargo.toml` is read with the `toml` crate in `rust_source/manifest.rs`, beside the configuration. It
says what a Rust file means and has nothing to do with the settings.

Only what holds in every run counts as "never". A piece of code can end in five ways: it holds, it
does not, it leaves the loop, it leaves more loops than one, or it leaves the function. What is known
of it is the set of ways in which it can end, and how those of its parts make up those of the whole is
the same in every language. `src/domain/choice.rs` answers it once, for `&&`, `||`, `if`, loops and one
piece behind another, and its tests hold each answer against every run there could be. A reader only
says what is a constant, which parts there are, and what leaves a loop or a function. Programs made at
random, in `src/cli/tests/property/runs.rs`, hold each reader against the runs they can have. A first
version asked three separate questions instead, and each form of code that none of them fitted was a
loss unseen.

Conditions of a build are kept as they are written until all that concern one thing are together,
since `unix` and `not(unix)` each hold sometimes and never both. `src/domain/condition.rs` answers for all of
them: for `cfg`, for the files of a `mod`, for `#[should_panic]` and for contracts. An earlier version turned
each into "always", "sometimes" or "never" too soon, in four places and each in its own way, and a review
found faults in three of them. A name in Python means what was last
said of it where it stands, so the names of a file are followed from top to bottom.

Whether a shell function runs cannot be told from one version alone: a harness such as `shunit2` runs
what no line names. What can be told is that the script called a test and no longer does. So a reader
says of each function whether it is called, and the domain compares the two (`Called` in
`src/domain/function.rs`). A first version judged each script by itself and was wrong both ways.

Which forms of switching a test off are known has an end. Following constants through three languages
finds a rarer form with each look at it and never all of them. A form is taken in if it is a usual way to
switch tests off or an oversight that happens, if it follows from a rule that stands here anyway, or if
what is missing would break INV-8. The others are named in the README under "What it does not find".

## Consequences

A mark such as `#[ignore]` is reported even in a file that seems to be left out, since a macro may
take it in unseen.

Both trees are read in the same way. A project with an unusual layout whose files `testloss` takes
for unreached has them so on both sides, and a finding appears only when that changes.

A shell script can cut out parts of itself and run them, so that its cases stand behind its own
`exit`. A script that hands a file it wrote to a shell is taken for one of these, and its `exit` for
no end. Two of the 425 changes in the evaluation needed this.

A `Cargo.toml` or `conftest.py` that cannot be read is an error like any other file (INV-8).
