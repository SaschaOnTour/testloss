# testloss: build order

A small command line program in Rust. It compares the tests of a Rust repository at an older git revision with the working tree and lists what the tests lost. It lives in its own repository, is published on crates.io, and knows nothing about any project that uses it: everything specific to a project stands in that project's configuration file.

Talk to the owner in German; write code, comments, documentation and commit messages in English. Commits, the license, the repository's visibility and every publish are the owner's to decide: ask first.

## Why it exists

Coding agents and people in a hurry make a test pass by removing or loosening it. In a large change nobody sees that. The reader of the report is a reviewer who asks one question: which checks existed before this change and do not exist now?

Two existing tools were looked at on 2026-12-31 (source read; testwash also run on a real repository):

- **testwash 0.25.0** works on the hunks of a diff. It offsets every removed `#[test]` against any added one, whatever its name, across all files. In 132 finished changes of a real repository, a comparison by name found vanished tests in 57 changes; testwash reported a deleted test in 6 of them. Of 112 assertion reports that were sorted, 56 were no loss: 37 reworded with as many assertions, 19 paired with an assertion of an unrelated new function.
- **specdiff 0.23.1** compares test names of two revisions, also against the working copy, and detects renames. Its result holds only names, the kind of change and the number of parameter cases, so nothing on assertions, `#[ignore]` or snapshots. It was not run.

The lesson from both: compare **whole test functions by name**, never diff hunks.

## What it does

`testloss --base <REV>` compares `<REV>` with the working tree, uncommitted and untracked files included (files git ignores are not). It reports:

1. **Vanished tests.** The unit is the function name in the whole repository. A test that moved to another file or crate under its name has not vanished. If several tests share a name, fewer of them afterwards is a loss.
2. **Renamed tests.** A vanished test whose assertions all stand in one new test is listed as renamed and is no finding.
3. **Switched-off tests.** The function is still there, but it gained `#[ignore]`, directly or through `cfg_attr`, or lost its test attribute.
4. **Tests with fewer or weaker assertions.** Fewer assertion macros than before; or as many, but fewer that compare a value (`assert_eq!` became `assert!`); or a lost `#[should_panic]`. Helper functions that hold assertions are compared the same way.
5. **Changed or deleted snapshots** (`*.snap`).
6. **Removed test data.** Files matching the configured patterns that are gone, or text files among them that lost lines.

What counts as a test: `#[test]`, any path ending in `::test` (such as `#[tokio::test]`), `#[wasm_bindgen_test]`, `#[rstest]`, and functions inside `proptest!`. What counts as an assertion: every macro whose name begins with `assert`, `debug_assert` or `prop_assert`, insta's included. The configuration can add names to both.

**Output:** text for people by default, JSON on request. Each finding names its kind, file, line and test, with the counts before and after. For something that is gone, file and line are those of the old revision, and the report says so.

**Exit code:** 0 no findings, 1 findings, 2 error. A file that cannot be read or parsed, an unknown revision or a broken configuration is an error with its cause, never a silent pass. Whether a finding blocks anything is up to the caller; there are no severities and no inline comment that silences a finding.

**Named limits, to stand in the README:** a changed expected value, a loosened condition inside `assert!`, a narrowed `proptest!` strategy and assertions behind a project's own macros are not detected unless configured.

## How to build it

- Tests first. Every kind of report has a case that must be reported next to a case that must not.
- Decide on the parser by trying it, not by reputation. The bodies of `proptest!` and other macros are token trees to most parsers and still have to be read.
- Before finishing, search the released crates once more for a tool that already does this.
- No network access at run time. The only program it may start is `git`.

### Cases that must be in the tests

| Before → after | Expected |
|---|---|
| a test with `assert_eq!` is deleted, an unrelated test is added in another crate | vanished |
| the same with a `#[should_panic]` test, one that asserts only in a helper, one with `insta::assert_snapshot!` | vanished, each time |
| a test moves to another file unchanged | nothing |
| a file is split into three, all tests kept | nothing |
| a test gets a new name, its assertions unchanged | renamed, no finding |
| two tests of one name in two crates, one is deleted | vanished |
| `assert_eq!(runs.len(), 2)` becomes `assert!(runs.len() >= 2)` | weaker |
| the call inside an `assert_eq!` gains an argument, the count stays | nothing |
| a new helper with `assert!` is added while an unrelated `assert_eq!` changes | nothing on the helper |
| three assertions become one | fewer, 3 → 1 |
| an assertion moves from a test into a helper it calls | decide with the owner; it looks like a loss |
| `#[ignore]` is added; `#[test]` is removed and the function stays | switched off |
| `fn`, braces or `#[test]` inside strings, raw strings and comments | not read as code |
| a Rust file that does not parse | exit 2, naming the file |

Beside these, a property test: from a generated set of test files, delete, rename, move or weaken a random test and add random new ones. Every loss must be reported, and nothing else. This matters because the prototype behind the figures above was only checked for false reports (19 of 911 tests it called gone still stood elsewhere under their name), never for what it misses.

### Done when

- every case above is a test and passes, and the property test runs in CI;
- it has run over the finished changes of a real repository the owner names, with its time measured and a sample of reports checked by hand, false reports counted. The regex prototype took 4 s for 132 changes; this is a comparison, not a target;
- the README says what it finds, what it does not find, and shows one real output;
- a version is ready to publish. The owner publishes it.
