# testloss

Lists the tests and assertions a change has lost, by comparing whole tests by name between a git
revision and the working tree. It reads Rust, Python and shell.

When code is moved and rewritten in one go, a test can disappear without anyone noticing. The diff
shows a deleted block and a new one, and a reviewer has to match them by hand. Coverage and a green
test run do not help, since a test that is gone cannot fail. `testloss` compares the tests of both
trees as a whole: one that moved is still there, one that is gone is reported, however much is new.

```console
$ testloss --base main
```

## What a report looks like

This is a finished change of [rustqual](https://github.com/SaschaOnTour/rustqual), the commit
`0002ce0d` against the one before it:

```text
3a2e8271 (3a2e8271fc919939b72b07bb5676f358fcc15971) against the working tree
compared, and nothing else (old → new):
  Rust: 802 → 807 files, 2773 → 2794 tests, 2808 → 2829 tests and asserting helpers together
  Python: 0 → 0 files, 0 → 0 tests, 0 → 0 tests and asserting helpers together
  Shell: 0 → 0 files, 0 → 0 tests, 0 → 0 tests and asserting helpers together
  snapshots: 0 → 0
  test data: 0 → 0 files

src/app/tests/pipeline/coupling.rs:93
  open_sdp_under: fewer assertions, 1 → 0
  now calls workspace_under, which holds 1 assertion (src/app/tests/pipeline/coupling.rs:106)

src/app/tests/projection_secondary.rs:50 (in 3a2e8271)
  project_coupling_threshold_filter_is_warning: test vanished

test vanished: 1, asserting helper vanished: 0, test attribute lost: 0, test ignored: 0, should_panic lost: 0, fewer assertions: 1, weaker assertions: 0, fewer cases: 0, snapshot deleted: 0, snapshot changed: 0, test data deleted: 0, test data lost lines: 0 | renamed, no finding: 0
```

A finding is a question and no verdict: the first test above moved its assertion into a helper, the
second one is gone. There are no levels of severity and there is no comment that silences a
finding. A test that was dropped on purpose stays in the report, and whoever reviews the change
decides.

## Installation

```console
$ cargo install testloss
```

It needs Rust 1.98 or newer to build and `git` to run. It opens no connection and writes no file.

## Usage

`testloss --base <REV>` compares the revision with the working tree, uncommitted and untracked
files included and ignored ones not. For a branch, compare with the commit it began at, or what was
added to `main` in the meantime looks lost:

```console
$ testloss --base "$(git merge-base main HEAD)"
```

| Option | |
|---|---|
| `--base <REV>` | the older revision, as git names it |
| `--format json` | the same report as JSON |
| `--config <FILE>` | another configuration than `testloss.toml` at the top of the repository |
| `--repo <DIR>` | a folder of the repository, if it is not the current one |

| Exit code | |
|---|---|
| 0 | compared, nothing lost |
| 1 | compared, with findings |
| 2 | an error: there is no report, and the message names the file or the revision |

A file that cannot be parsed is an error in either tree. It is never left out in silence. In shell
that includes one form that is valid: the patterns of a `case` within `$(…)` have to be written as
`(a)` and not as `a)`.

## What it finds

| Finding | When |
|---|---|
| test vanished | fewer tests of a name than before, wherever they stand |
| asserting helper vanished | the same for a function that asserts and is no test |
| test attribute lost | the function is there, but no longer runs as a test |
| test ignored | it is still there but no longer runs, or not always: newly `#[ignore]`, `skip`, `xfail`, or one of the ways below |
| `should_panic` lost | |
| fewer assertions | in the same test, where one that is never reached or compares constants does not count; a helper it now calls and that asserts is named beside it |
| weaker assertions | as many as before, but fewer that say what a value is: `assert_eq!` became `assert!` |
| fewer cases | Rust: rows taken out of a table in a test, or `#[case]` above it |
| snapshot deleted, changed | `*.snap`, without the header that `insta` writes |
| test data deleted, lost lines | the files that the configuration names |

A test that has another name but the same body, or that holds every assertion of the old one, is
listed as renamed and is no finding. A test file that is split into several is no finding either.

Where the cause is not at the test itself, the report names it:

```text
tests/it/orders.rs:12
  an_empty_order_is_refused: test ignored
  because: no `mod` takes this file into a crate
```

An assertion that is never reached stands behind a `return` that always comes, or under `if false`.
One that compares constants is `assert!(true)` or `assert_eq!(1, 1)`. `assert!(false)` counts, since
it checks that nothing gets there.

### Rust

A test is a function with an attribute such as `#[test]`, `#[tokio::test]` or `#[rstest]`, one in
`proptest!`, or one whose name begins with `test_`. An assertion is a macro, function or method
whose name begins with `assert`, `debug_assert` or `prop_assert`.

A table is an array or `vec![…]` in the body of a test, outside its assertions. It is held against
the array of the new test that shares the most rows with it, and reported if that one is shorter.
One of which no row is left is not reported, since it cannot be told what became of it.

A test does not run if a `cfg` at it, its module or its file never holds in a test run, and only
sometimes if that depends on the build, as `cfg(unix)` and `cfg(feature = "…")` do. It does not run
either if no `mod`, `#[path]` or `include!` takes its file into a crate, or if `Cargo.toml` sets
`test = false` for the target or `autotests = false`. A file with no package above it is not judged.

### Python

The files are `test_*.py` and `*_test.py`. A test is a function or method whose name begins with
`test`. An assertion is an `assert` statement, a call of a name that begins with `assert`, or
`raises`, `warns` and `deprecated_call` of `pytest`.

A decorator of `unittest` or `pytest` switches a test off, and so does one on its class, or
`pytestmark` in its class or file. So do `__test__ = False`, a `skip` or `importorskip` outside any
function, `collect_ignore` in a `conftest.py`, a later definition of the same name, and a class
without a base whose name does not begin with `Test`.

### Shell

The files are `*.bats`, `*-test.sh`, `*-tests.sh`, `*_test.sh` and `*_tests.sh`. Three forms are
read as tests: functions whose name begins with `test_`, `@test` in bats files, and calls of the
helpers that the configuration names. Such a call is known by its words, so one with another word
in it is reported as vanished. If a new call shares an argument with it that no other call holds,
the report names it:

```text
scripts/hook-tests.sh:412 (in main)
  expect pass "a file outside the project": test vanished
  perhaps changed into: expect block "a file outside the project" (scripts/hook-tests.sh:415)
```

What stands behind an `exit` outside any function does not run, and neither does a `test_` function
that is only called there. A script that writes a file and has a shell run it may run parts of
itself in that way, so its `exit` is not taken for the end.

## Configuration

`testloss.toml` at the top of the repository. All of it is optional, and an unknown key is an error.

```toml
# Files that are not compared.
exclude = ["vendor/**"]
# Files whose lines are test cases. A line that is gone is reported.
test_data = ["tests/cases/*.txt"]
# Rust attributes that make a function a test, beside the known ones.
test_attributes = ["scenario"]
# Names that assert, beside the known ones, in all languages.
assertions = ["ensure", "expect_that"]

[python]
files = ["checks/*.py"]

[shell]
files = ["ci/checks/*"]

# The helpers whose calls are tests, for the files each pattern matches.
[shell.helpers]
"hook-tests.sh" = ["expect", "refuses"]
```

Patterns are written as in `.gitignore`: `*` stays within a folder, `**` does not, and a pattern
without a slash fits in every folder. A pattern that matches no file, and a helper that is called
nowhere, are pointed out in the report, since they may be misspelled. So is a change of the
configuration itself.

## What it does not find

- **Another expected value.** `assert_eq!(n, 2)` that became `assert_eq!(n, 3)` counts the same.
- **A loosened condition** within an assertion: `assert!(n > 5)` that became `assert!(n > 0)`.
- **A narrowed strategy** in `proptest!`.
- **Cases taken out of a table** in Python or shell, a `subTest` loop included, or out of a constant
  that a Rust test only names.
- **Assertions behind the macros or functions of a project**, unless the configuration names them.
- **A check made without an assertion,** such as `expect_err` or `panic!` in Rust and `[ … ]` in
  bats, when the test itself remains.
- **A test left early under a condition:** a `return` or `skipTest(…)` under an `if`, a
  `std::process::exit`, or a `skip` in a parameter of `pytest`.
- **A rewritten expectation** in an inline snapshot of `insta`. It is another expected value.
- **Tests a build or a call leaves out** in other ways: `harness = false`, `members` and `exclude` of
  a workspace, modules made by a macro, and the options of `pytest` in `pytest.ini` or
  `pyproject.toml`, such as `python_classes`, `testpaths`, `--ignore` and `--deselect`. The tests in `examples` and
  `benches` are taken to run, though a plain `cargo test` leaves them out.
- **A comparison of constants in shell.**
- **Tests that are generated:** functions a macro puts together, and shell cases made in a loop.
- **Shell cases of a helper nobody configured,** and calls within `$(…)`.
- **Doc tests.**

A rename is recognised by the assertions. Where a vanished test held only a common one, such as
`assert!(result.is_ok())`, an unrelated new test can hold it too and is then listed as the renamed
one. The list of the renames is short, and worth a look for that reason.

## How sure is it

Every loss in the table above is a test of its own, and random changes to random tests in each
language are compared with what was really done to them. It was run over 425 finished changes of two
repositories, one of which holds tests in all three languages. A second count of the names of the
tests, made by other means, found no lost test that was missed and none that was reported without
cause. Half of the changes took less than 0.6 seconds, and the slowest took about 2. [docs/invariants.md](docs/invariants.md) says what must always hold
and what sees to it.

## License

[MIT](LICENSE)
