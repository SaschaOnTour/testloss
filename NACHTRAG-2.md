# testloss: second addition to the build order

The owner decided on 2026-12-31 that `testloss` also covers the tests written in Python and in shell. Many repositories guard their build and their hooks with such tests, and a lost one there is as silent as one in Rust.

**Order:** Rust stays the first step and is not held up by this. Python follows, then shell. Whether a version is published before all three are done is the owner's decision.

The unit stays what it is in Rust: a named check, compared over the whole repository, never a diff hunk. Moves, renames, several tests of one name, the exit codes and the property test of the build order hold for all three languages.

## 1. Python

**Files:** `test_*.py` and `*_test.py`; the configuration can add patterns.

**A test** is a function or method whose name begins with `test`. **An assertion** is an `assert` statement, or a call whose last name begins with `assert`, such as `self.assertEqual(…)` or `mock.assert_called_once()`. A function without the name that holds an assertion is compared as a helper, as in Rust.

**Switched off** means a new `skip`, `skipIf`, `skipUnless` or `expectedFailure` from `unittest`, or `pytest.mark.skip`, `skipif` or `xfail`, on the test or on its class.

| Before → after | Expected |
|---|---|
| a test method is deleted, an unrelated one is added in another file | vanished |
| a method moves to another class or file under its name | nothing |
| two classes hold a method of one name, one is deleted | vanished |
| a test method gets a new name, its assertions unchanged | renamed, no finding |
| `self.assertEqual(n, 2)` becomes `self.assertTrue(n >= 2)` | weaker |
| three assertions become one | fewer, 3 → 1 |
| `@unittest.skip("…")` is added to a test, or to its class | switched off |
| `def test_x` stands inside a string that the test writes to a file | not read as a test |
| a function `test_connection` in a file that matches no pattern is deleted | nothing |
| a Python test file that does not parse | exit 2, naming the file |

## 2. Shell

Shell has no common form of a test, so three are read:

1. a function whose name begins with `test_`, as shunit2 runs them,
2. `@test "name" { … }` in `*.bats` files,
3. **a call to a helper the configuration names.** Home-made test scripts state each case as one call: `run clean "a derive attribute is not a suppression"`, or `expect_block 'git push --force' "a force push"`.

**Files:** `*.bats`, `*-test.sh`, `*-tests.sh`, `*_test.sh` and `*_tests.sh`; the configuration can add patterns and names the helpers, per file pattern, since a short name such as `t` or `run` means something else elsewhere.

**The identity of a helper call** is the helper's name with its arguments as they are written, blanks between them normalised. A changed call is therefore one that is gone. That is wanted where the expected result changes (`run clean "x"` → `run growth "x"`), and it is noise where only a word in the label changes. Try whether a gone call can be shown beside the new call that shares its label or its other arguments, as "changed", without hiding a real loss. Show the owner both counts.

Calls stand several to a line after `;`, run over several lines inside quotes, and stand behind `&&`. Line comparison is no way to do this: in a rough count over 38 finished changes of a real repository that touched script tests, lines of shell tests were gone in 32 of them, at most 7 lines in half of the changes and 180 in the largest. Decide on the parser by trying it on real files, heredocs and `$'…'` included.

| Before → after | Expected |
|---|---|
| `run clean "x"` is deleted, `run clean "y"` is added | vanished |
| two calls on one line, the second is deleted | vanished, once |
| a call whose quoted argument spans three lines is deleted | vanished, at its first line |
| a call moves to another configured file | nothing |
| the same call stands twice, one is deleted | vanished |
| only the blanks between the arguments change | nothing |
| `run clean "x"` becomes `run growth "x"` | reported |
| a call is commented out | vanished |
| the helper's name stands in a string, a comment or a heredoc | not read as a call |
| a call to a helper the configuration does not name is deleted | nothing |
| a bats test is deleted | vanished |
| `skip` is added to a bats test | switched off |
| a shell file that does not parse | exit 2, naming the file |

## 3. The report

The first lines name the languages that were compared and how many files and tests each had in the old revision, so that "nothing lost" can be told from "nothing read". A configured helper that is called nowhere in either revision, and a configured pattern that matches no file in either, are named in the report: that is how a misspelled name shows.

The counts at the end are kept per kind over all languages; the JSON output also gives them per language.

## 4. Limits for the README

This replaces "tests in other languages" in the first addition. Not found: cases taken out of a table or a `subTest` loop, a `skipTest(…)` or an early `return` inside a test's body, shell cases generated in a loop, shell cases of a helper nobody configured, and doc tests.

## 5. Done when

The cases above are tests, the property test also generates Python and shell files, and both have run over finished changes of a real repository the owner names, with a sample checked by hand in both directions: reports that are no loss, and losses that were not reported. For Python there is a figure to compare with: a rough count by name found 57 test functions gone in 5 of the 38 changes.
