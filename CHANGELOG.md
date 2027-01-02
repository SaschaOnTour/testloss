# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2027-01-02

### Added
- `case changed` for the call of a shell helper that is there with other words, with both sides. It was
  reported as `test vanished`, in some cases with a hint. In the JSON it is the kind `case_changed`, so
  whoever counted lost shell cases by `test_vanished` has to count both. Its `schema` is 2 for that reason.
- A vanished test or helper names the new one that holds all it asserted, as `perhaps now`.

### Fixed
- A change that took a name or a pattern out of `testloss.toml`, or excluded a file, hid what the same
  change lost. The configuration of the older revision now counts as well, also where it is a link or a link
  took its place.
- A shell script with many `case` in each other could keep the program busy for minutes. More than six are an
  error now. A `( case … esac )` in one line was refused as wrong syntax.
- A new test is no longer taken for a vanished one only because both hold an assertion that other tests
  have too. Nine of ten words of the two have to be the same then, or the old one is reported as vanished.

## [0.1.0] - 2027-01-01

### Added
- Compares the tests and assertions of a git revision with those of the working tree, by name and
  over the whole repository, for Rust, Python and shell.
- Reports vanished tests and asserting helpers, lost test attributes, newly ignored tests, lost
  `should_panic`, fewer and weaker assertions, fewer cases in a table of a Rust test, deleted and
  changed snapshots, and lost test data.
- Reports contracts in Rust that became weaker, condition by condition, and functions that are gone with
  theirs.
- Reports tests that still stand there but no longer run: under a `cfg`, in a file that no `mod` takes
  in, in a target that `Cargo.toml` switches off, with a name that is taken again, left out by
  `conftest.py`, behind an `exit` in shell, or in a shell function that nothing calls any more. The
  report says why.
- Does not count assertions that are never reached or that compare constants, and counts
  `pytest.raises` and its like. Follows `if`, `match`, loops, `&&` and `||` for that, as far as
  constants decide them.
- Takes the conditions of a build in one file together, the names of a Python file from top to
  bottom, and the marks of a class from its bases in the file.
- Lists renamed tests apart, names the asserting helper a changed test now calls, and names the new
  call of a shell helper that a vanished one may have become.
- Says of each finding and rename whether it is about a test or a helper.
- Text and JSON output, and `testloss.toml` for the names and files of a project.
