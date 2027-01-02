# testloss

Safeguards the work of AI agents: it lists the tests and assertions a change has lost, and the contracts it
made weaker. For that it compares whole tests by name between a git revision and the working tree. It
reads Rust, Python and shell.

An agent that is to make everything green has more than one way to get there. It can mend the code. It can
also drop the test, take the assertion out, mark the test as ignored, or let a contract ask for less. Often
nobody meant to: when code is moved and rewritten in one go, a test just does not arrive. Each time the run
is green and the agent reports that it is done.

Coverage and a green test run do not help, since a test that is gone cannot fail. The diff shows a deleted
block and a new one, and agents write more of them than a person can match by hand. `testloss` compares
the tests of both trees as a whole: one that moved is still there, one that is gone is reported, however
much is new.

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

test vanished: 1, case changed: 0, asserting helper vanished: 0, test attribute lost: 0, test ignored: 0, should_panic lost: 0, fewer assertions: 1, weaker assertions: 0, weaker contract: 0, fewer cases: 0, snapshot deleted: 0, snapshot changed: 0, test data deleted: 0, test data lost lines: 0 | renamed, no finding: 0
```

A finding is a question and no verdict: the first test above moved its assertion into a helper, the
second one is gone. There are no levels of severity and there is no comment that silences a
finding. A test that was dropped on purpose stays in the report, and whoever reviews the change
decides.

## Working with agents

**The agent runs it itself,** before it says that it is done. Then it hears of a lost test while it still knows
what it did, and can bring it back. A few lines in `CLAUDE.md` or `AGENTS.md` are enough:

```text
Before a change is done, run `testloss --base "$(git merge-base main HEAD)"`. For each finding, first ask
whether the loss was meant at all. If not, bring the test back. If so, say where the same thing is checked
now, or why it no longer has to hold.
```

**The gate does not rely on that.** With findings `testloss` ends with exit code 1, so a step in CI is red. Since
a loss can be meant, it needs a way to be let through. This project asks for a written reason: its gate is red
until each finding has one in [docs/lost-tests.md](docs/lost-tests.md), which
[scripts/lost_tests.py](scripts/lost_tests.py) checks. An agent can write such a reason itself, so somebody
else holds it against the code, be it a person or a second agent.

No comment and no attribute in the code silences a finding. What the configuration leaves out is set in one file, and
a change to that file is pointed out in the report.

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
that includes two forms that are valid: a `select`, and a `case` within `$(…)` whose patterns are
written as `a)` and not as `(a)`. A mistake within `$(…)` is an error too, as it is for `bash -n`. So is a script
with more than six `case` or sixteen parentheses in each other, since reading it could take for ever.

There is one exception. In quotes such a `case` is read up to its first pattern only, and a mistake behind that
goes unseen, so exit code 0 does not prove that a shell script is valid. `bash -n` does.

## What it finds

| Finding | When |
|---|---|
| test vanished | fewer tests of a name than before, wherever they stand |
| case changed | shell: a call of a helper that is there with other words, see [below](#shell) |
| asserting helper vanished | the same for a function that asserts and is no test |
| test attribute lost | the function is there, but no longer runs as a test |
| test ignored | it is still there but no longer runs, or not always: newly `#[ignore]`, `skip`, `xfail`, or one of the ways below |
| `should_panic` lost | |
| fewer assertions | in the same test, where one that is never reached or compares constants does not count; a helper it now calls and that asserts is named beside it |
| weaker assertions | as many as before, but fewer that say what a value is: `assert_eq!` became `assert!` or `assert_ne!` |
| weaker contract | Rust: a condition of `#[requires]`, `#[ensures]` or `#[invariant]` is gone or changed, or is checked in fewer builds, or callers have to keep a new one |
| fewer cases | Rust: rows taken out of a table in a test, or `#[case]` above it |
| snapshot deleted, changed | `*.snap`, without the header that `insta` writes |
| test data deleted, lost lines | the files that the configuration names, in UTF-8, or in UTF-16 with its mark at the beginning; of any other file with zero bytes only that it is gone |

A test that has another name but the same body, or that holds every assertion of the old one, is
listed as renamed and is no finding. If a test that is still there holds the same assertions, such as a
lone `assert!(result.is_err())`, they do not say enough, and the two bodies must have nine of ten words in
common. Otherwise the test is reported, and the new one named beside it as `perhaps now`, unless that one
already stands for another old test. A test file
that is split into several is no finding either.
What is said of a function that is no test but asserts or has a contract has `(helper)` behind its
name; in JSON each finding and each rename has a `role`.

Where the cause is not at the test itself, the report names it:

```text
tests/it/orders.rs:12
  an_empty_order_is_refused: test ignored
  because: no `mod` takes this file into a crate
```

An assertion is never reached if no run can get to it: under `if false`, in the `else` of `if true`,
in the second part of `false && …`, behind a `return` that always comes, also when each branch of an
`if` or a `match` has one, or behind a loop that never ends. Such a condition is made of `true`,
`false`, not, and, or; what the run decides is no finding. An assertion that compares constants is
`assert!(true)` or `assert_eq!(1, 1)`. `assert!(false)` counts, since it checks that nothing gets
there.

### Rust

A test is a function with an attribute such as `#[test]`, `#[tokio::test]` or `#[rstest]`, one in
`proptest!`, or one whose name begins with `test_`. An assertion is a macro, function or method
whose name begins with `assert`, `debug_assert` or `prop_assert`.

A table is an array or `vec![…]` in the body of a test, outside its assertions. It is held against
the array of the new test that shares the most rows with it, and reported if that one is shorter.
One of which no row is left is not reported, since it cannot be told what became of it.

A contract is an attribute whose name is `requires`, `ensures` or `invariant`, also with `debug_` or
`test_` before it, as `contracts`, `kani` and others have them. An `invariant` at an `impl` is one of
each method in it that takes `self`. Its conditions count one by one, whatever joins them: `&&`, a comma or another
attribute. Which of two asks for more is not known, so the report names the one that is gone and the
one that is new:

```text
src/stock.rs:88
  take (helper): weaker contract
  gone: ensures(self.len() < old(self.len()))
  new: ensures(self.len() <= old(self.len()))
```

A new `ensures` or `invariant` is no finding. A new `requires` is, since callers have to see to more.
A function with a contract counts as one that asserts, so it is reported when it is gone.

A test does not run if a `cfg` at it, its module or its file never holds in a test run, and only
sometimes if that depends on the build, as `cfg(unix)` and `cfg(feature = "…")` do. It does not run
either if no `mod`, `#[path]` or `include!` takes its file into a crate, or if `Cargo.toml` sets
`test = false` for the target or `autotests = false`, or names another file for it. Conditions in one
file are taken together: under `cfg(unix)` nothing with `cfg(not(unix))` is ever there. With
`required-features` it runs only sometimes. A file with no package above it is not judged.

### Python

The files are `test_*.py` and `*_test.py`. A test is a function or method whose name begins with
`test`. An assertion is an `assert` statement, a call of a name that begins with `assert`, or
`raises`, `warns` and `deprecated_call` of `pytest`.

A decorator of `unittest` or `pytest` switches a test off, also under another name that an import or
a variable of the file gives it, and so does one on its class, or `pytestmark` in its class or file.
So do `__test__ = False`, a `skip` or `importorskip` outside any function, `collect_ignore` and
`collect_ignore_glob` in a `conftest.py`, anything later in its scope that takes its name, such as
`test_a = None`, and a class that `pytest` does not collect: one whose name does not begin with `Test`,
or one with a constructor, unless it has a base from elsewhere. A class has the marks of its bases in the
same file, and a test runs as long as one class of the file that has it runs it. A test also gives itself
up with `pytest.skip(…)`, `pytest.xfail(…)`, `self.skipTest(…)` or `raise SkipTest` if each way through it ends with one. A name
means what the file last said of it above that place and in that scope, so a function or a parameter
`skip` is not the one of `pytest`.

`__test__ = False` at a class is no loss if another class of the file has it as a base and says
`__test__ = True`.

### Shell

The files are `*.bats`, `*-test.sh`, `*-tests.sh`, `*_test.sh` and `*_tests.sh`. Three forms are
read as tests: functions whose name begins with `test_`, `@test` in bats files, and calls of the
helpers that the configuration names. Such a call is known by its words, so one with another word
in it is another one. If a new call shares an argument with it that no third call holds, or eight of ten
words, the old one is reported as changed, and otherwise as vanished. Each new call stands for one old one at
most: first for one it shares such an argument with, then for the one whose words are most like its own. A
changed one is a finding too, since it can be the expected result that turned around:

```text
scripts/hook-tests.sh:412 (in main)
  expect pass "a file outside the project": case changed
  into: expect block "a file outside the project" (scripts/hook-tests.sh:415)
```

What stands behind an `exit` or `exec` outside any function does not run, nor what stands behind a
`break` in a loop or what `true` and `false` keep out, as in `false && …`. A script that writes a file
and has a shell run it may run parts of itself in that way, so its `exit` is not taken for the end.

A `test_` function runs no more if the script called it before, be it through other functions, and
nothing that runs calls it now, or if another function takes its name before it is called. The same
holds for a case in a function. A name is a call wherever a
command that is reached has it: among the arguments, in a list, or within `$(…)`, but not in what
`echo` and `printf` only say. These may run though nothing names them:

- what the script looks for, as with `declare -F`, `grep '^test_'`, `"test_$i"` or `test_*`
- every function of a script that reads another one, as `. shunit2` does, and runs no test itself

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
nowhere, are pointed out in the report, since they may be misspelled.

A change of the configuration does not hide what the same change lost. If the file stood in the older
revision, its names and patterns count as well, and the report says so for each that is gone from it.
A file that it newly excludes is compared once more, unless the change brought the file itself. One that it
gives another language is read in each tree in the language it had there. If the
older revision has no such file, the one there is counts for both. If the older one is broken, or a link
that leads to no file, the run ends with exit code 2.

A change that repairs such a configuration would stay red until it is merged, since the older revision is
still broken. Until then, name the repaired one under a path that the older revision does not have. It counts
for both trees, and the report says so:

```bash
cp testloss.toml testloss-repaired.toml
testloss --base origin/main --config testloss-repaired.toml
```

## What it does not find

Whether a test still runs is read from the code and not tried out. `testloss` knows the forms in which
tests are usually switched off and does not imitate three languages in every detail, so a rare form goes
unseen, or is reported though nothing is lost. To know for certain which tests run, compare the lists of
the test runners before and after. What is known to be missing:

- **Rare ways around a test or an assertion:** a constant as a pattern, as in `match false { true => … }`,
  `std::cfg!(…)`, a `return` within the elements of a `vec![…]`, a mark that is called on a function in place,
  a skip in a `try` that catches something else, and in shell `;&`, `builtin exit` and `command exit`.
- **A shell test that another function of its name replaces,** if any function is called between the two.
- **A tuple of one** that lost its comma, `(x,)` that became `(x)`. Such a comma counts as formatting.
- **Another expected value.** `assert_eq!(n, 2)` that became `assert_eq!(n, 3)` counts the same.
- **A loosened condition** within an assertion: `assert!(n > 5)` that became `assert!(n > 0)`.
- **A narrowed strategy** in `proptest!`.
- **Cases taken out of a table** in Python or shell, a `subTest` loop included, or out of a constant
  that a Rust test only names.
- **Assertions behind the macros or functions of a project**, unless the configuration names them.
- **One condition that took the place of another:** `cfg(unix)` that became `cfg(windows)`, another
  `skipif`, or a feature that is no longer on by default. All that is compared is whether a test runs
  always, sometimes or never.
- **Conditions of a build in two files** that only together are never met: `cfg(unix)` at the `mod` and
  `cfg(not(unix))` in its file. That test is reported as one that runs sometimes.
- **An assertion whose verdict nobody hears:** one under `except AssertionError: pass`, in `suppress`, in
  `catch_unwind`, in a closure that nothing calls, or before `|| true` in shell, and a test that became
  `#[should_panic]`.
- **What a contract asks through a function:** `#[ensures(is_sorted(&ret))]` says the same as before when
  `is_sorted` itself asks for less.
- **A contract that only one of two builds keeps:** a function that became two, one under
  `cfg(feature = "x")` with the contract and one under `cfg(not(feature = "x"))` without it.
- **An `#[invariant]` at a loop,** and where a contract is checked if only the `use` says so, as with
  `use kani::ensures`.
- **Contracts that are switched off** for a whole crate, as with `disable_contracts` of the crate `contracts`,
  and those that Python keeps in decorators.
- **Another `expected`** in `#[should_panic(expected = "…")]`.
- **A check made without an assertion,** such as `expect_err` or `panic!` in Rust and `[ … ]` in
  bats, when the test itself remains.
- **A test left early under a condition:** a `return` or `skipTest(…)` under an `if`, a
  `std::process::exit`, or a `skip` in a parameter of `pytest`. Nor is a Python or bats test that is
  only defined under an `if` which the run decides.
- **Tests that a setup leaves out:** a `skip` in `setUp`, in a fixture or in the `setup` of bats, and
  marks that come from another file. The same goes for what Python code does to such lists and marks in
  other ways than named above, such as `pytestmark += […]` and `collect_ignore.remove(…)`.
- **An assertion under a condition of the build,** such as `#[cfg(unix)]` on the statement. On the
  test itself it is reported.
- **A rewritten expectation** in an inline snapshot of `insta`. It is another expected value.
- **Tests a build or a call leaves out** in other ways: `harness = false`, `members` and `exclude` of
  a workspace, modules made by a macro, and the options of `pytest` in `pytest.ini` or
  `pyproject.toml`, such as `python_classes`, `testpaths`, `--ignore` and `--deselect`, and the folders
  that `pytest` passes over by itself, such as `build`, `dist` and `node_modules`. The tests in
  `examples` and `benches` are taken to run, though a plain `cargo test` leaves them out.
- **A comparison of constants in shell.**
- **A call taken out of a shell script** if the name still stands in another command, such as a usage
  text in a function, or a pattern that fits it, or if the script runs no test itself any more and reads another one, which may
  do it.
- **A Python method that is switched off from outside its class,** as in `TestA.test_a = None`, and an heir of
  a class within another class that `pytest` does not collect.
- **A Rust module in braces whose folder depends on the build,** by a `path` in a `cfg_attr`. The first one named
  is looked at. For a `mod name;` all are.
- **A first contract that came together with a new name,** or two methods that swapped both their bodies and a
  contract.
- **Wrong syntax behind the first pattern of a `case` within `$(…)`.** The script would not start with it.
- **Tests that are generated:** functions a macro puts together, and shell cases made in a loop.
- **Shell cases of a helper nobody configured,** and calls within `$(…)`.
- **Doc tests.**

A rename is recognised by the assertions. An unrelated new test that holds the same ones is listed as the
renamed one if no test that is still there holds them as well. The list of the renames is short, and worth a
look for that reason.

## What it may report though nothing is lost

- **A Python class whose tests a class in another file takes up,** if it says `__test__ = False` or is
  not collected by itself. A file is read by itself, so the base class seems to be switched off.
- **A test split in two for two kinds of builds,** one under `cfg(unix)` and one under
  `cfg(not(unix))`. Each of them runs only sometimes, and that the other fills the gap is not seen.
- **A skip within a `with` that catches it,** if what stands there is a function of the project.
  `raises`, `assertRaises`, `suppress` and `subTest` are known.
- **A shell script that leaves its calls to others,** such as one that became a library of another
  script, or that a runner such as `bash_unit` reads from now on. All that can be seen is that
  nothing in it calls the tests any more.
- **Two tests of one name that changed places** and were changed on the way. The place goes before
  the assertions, or a test could make up for what another one in its place has lost.
- **A condition of a contract in other words:** `x > 0` that became `0 < x`, or one that became stricter
  without the old one in it, such as `ret < 99` that became `ret < 10`.
- **Names that do not mean the usual here:** a decorator of the project called `fixture`, a shell function called
  `false` or `exit`, `@dataclass(init=False)`, or the file of an `include!(concat!(…))`.
- **Test data in UTF-32,** which is taken for UTF-16 and counted wrongly, or for no text at all.
- **A contract that moved under other conditions of the build while its function got another name.** Without the
  new name it is compared build by build.

## How sure is it

Every loss in the table above is a test of its own, and random changes to random tests in each
language are compared with what was really done to them. It was run over 425 finished changes of two
repositories, one of which holds tests in all three languages. A second count of the names of the
tests, made by other means, found no lost test that was missed and none that was reported without
cause. [docs/evaluation.md](docs/evaluation.md) has the numbers and says what they do not show, and
[docs/invariants.md](docs/invariants.md) what must always hold and what sees to it.

## An experiment with plain Rust

Code that AI writes needs more than a compiler that accepts it, and others are at work on that:

- [Rattle](https://github.com/anthropics/rattle), a research preview of Anthropic, is a language like Rust whose
  compiler proves that a function keeps its contract.
- [Blood](https://github.com/anomalyco/blood), which is pre-alpha, is a language with `requires` and `ensures`
  built in.
- [Anneal](https://github.com/google/anneal) of Google, which is alpha, keeps Rust as it is and proves, with Lean,
  that the code does what its specification says.

This project is also an attempt to come close to that experience with the usual tools of Rust, and it is its own
test of how far that goes.

**What comes close:** the contract stands at the function, and the agent hears of a broken one while it still
builds. It cannot quietly leave one out, since the gate asks for a contract or a reason. It cannot quietly make
one weaker either, since that is a finding.

**What does not:** it is no proof. Contracts are checked for the inputs that are tried, and the proofs reach only
small functions.

**What none of them solves:** a contract says what somebody thought to write down. A proof can show that the
code keeps it, and not that it asks for the right thing. This project has its own example. The first version of
the check for weakened contracts kept all its contracts, and every test was green. Still it took an `#[invariant]`
at an `impl` to hold for functions without `self`, and missed it altogether above `impl<K, V>`. The
contracts could not know, since whoever wrote them had thought the same. A second look found the one and
somebody else the other.

## How it is built

`testloss` is itself written by AI agents, so it is held to what it asks of others. An agent does not see its
own blind spots, and one check has blind spots of its own. Each of these tools asks another question, and
one command, `scripts/gate.sh`, runs most of them for every change. CI runs all of them. The results are those
of 2027-01-01.

| Tool | Question | Why it is here | Result |
|---|---|---|---|
| Contracts, with [`contracts`](https://crates.io/crates/contracts) | Does each function keep what it promises? | They stop a wrong result where it arises, also in the released program: it ends with exit code 2 and not with a wrong report. | More than 150 `#[requires]` and `#[ensures]`. They alone notice 778 of 1019 faults built in on purpose. |
| Small inputs | Do the contracts hold for every input up to a size? | Comes closest to a proof where Kani cannot follow, over maps and strings. | They hold. |
| [Kani](https://github.com/model-checking/kani) | Is it proven? | It follows every input up to a length at once instead of trying some. | Two functions over bytes are proven: the one that splits snapshots and the one that reads git's answers. Over maps and strings it came to no end. |
| [turtles](https://crates.io/crates/turtles-cli), with [a patch](scripts/turtles.patch) | Would a test notice if the code were wrong? | It changes the program in thousands of places and expects a red test each time. Coverage only says that a line ran. | More than 3,500 changes, of which some 290 do not compile. A test fails for each of the others, but for some 15 that only make it run over its time. |
| [rustqual](https://github.com/SaschaOnTour/rustqual) | Does the structure hold? | Agents tend to copy code, let files grow and reach across layers. The architecture is a file, `rustqual.toml`, and breaking it is red. | No findings, and no exception in the code. |
| `ridx` | Who uses what? | Gives rustqual an index of the code, so that it can tell items of one name apart, and serves as the language server. | |
| [proptest](https://crates.io/crates/proptest) | Does it hold for changes nobody thought of? | Makes trees at random, changes them and compares the report with what was really done. | They agree. |
| [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) | Can any input bring it down? | Feeds random bytes to the readers of the three languages and of git's answers. | No crash so far. |
| `cargo llvm-cov` | Which line does no test reach? | Shows gaps before the slower tools run. | More than 99 % of the lines are reached. |
| `testloss` | Has this change lost a test? | It runs over its own changes, once as it is now and once as it was before, so that a change cannot hide its own losses. | Each loss has a reason in [docs/lost-tests.md](docs/lost-tests.md). |

Clippy, `cargo deny`, `cargo shear`, `typos`, `shellcheck` and `actionlint` see to the rest. Nix gives every
machine the same versions of all that the gate runs.

**The contracts are measured, or they would be decoration.** At first they noticed 22 of 53 faults, and most
of what they let pass was the worst kind: a loss that is found and not reported. Since then the gate asks for a
share that only ever rises: 206 of 334, 425 of 606, 604 of 840, 674 of 909, and now 778 of 1019. Up to the
third of these a fault also counted that only made a test run over its time. Without those it was 644 of 895
just before the fourth.

**What all of this did not find.** With everything green, outside reviews still found wrong results. The
second one made 50 inputs aimed at suspected weak spots, and 31 of them came out otherwise than it expected.
By now all 50 come out as expected. The third one went on to rarer forms, and 43 of its 112 inputs came out
otherwise. 22 of them had a few common causes, which are mended. The other 21 are
[limits](#what-it-does-not-find) from here on, since a list of rare forms has no end. The fourth one found that
mending the third had broken something: a file with many conditions was no longer equal to itself. 52 of its
120 inputs came out otherwise, of which 29 are mended and 23 are limits. It also saw that the count of the
contracts could turn green only because the computer was slower. A fifth one
repeated all of them and found nothing new that is wrong in ordinary use. Tools find what somebody thought to ask, so
somebody else has to look as well.

**What all of this brought.** Most of the faults were found by outside reviews and by an agent that had not written
the code, most gaps in the tests by mutants. Contracts turned a wrong report into an error where every
test was green. Together they made it possible to rebuild whole parts within hours and to know what became
different. [docs/what-it-brought.md](docs/what-it-brought.md) says who found what, what it costs and what we would
take along.

[docs/adr](docs/adr) says why each decision was made and [docs/invariants.md](docs/invariants.md) which
function keeps which rule.

## License

[MIT](LICENSE)
