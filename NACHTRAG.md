# testloss: addition to the build order

Points that a review of the first user's plans turned up. They change the build order where they differ from it.

## 1. What counts as a test and as an assertion

Shared test suites are often plain functions without a test attribute: `pub async fn test_filters_by_status<S: Store>(store: &S)`, called from one suite function, which each implementation calls from a single `#[test]`. And many tests check only through helpers such as `assert_still_running(…)`.

- **An assertion** is a macro **or a called function or method** whose name begins with `assert`, `debug_assert` or `prop_assert`.
- **A test** is a function with a test attribute, a function inside `proptest!`, **or a function whose name begins with `test_`**.
- **The unit of comparison** is every function that is a test or holds an assertion. If it is gone by name, it is reported as vanished. Moves and renames are treated as before. The report says whether the function was a test or a helper.

| Before → after | Expected |
|---|---|
| `test_x` without a test attribute, which asserts only through a helper, is deleted together with its call; the calling `#[test]` stays | vanished |
| `test_x` without a test attribute, which checks only with `.expect(…)`, is deleted | vanished |
| such a function moves to another crate under its name | nothing |
| a plain helper without an assertion is deleted | nothing |
| a test drops one of its two calls to `assert_still_running(…)` | fewer, 2 → 1 |
| a test replaces `assert!(x)` by a call to `assert_x(…)` | nothing |

## 2. Lost lines in test data

A text file among the configured test data is reported when lines of the old file are no longer in the new one, with their number. A changed line counts, an added or moved one does not.

## 3. `--config <FILE>`

The configuration file can be named on the command line. Without the option, `testloss.toml` at the repository's top level is read if it exists.

## 4. The report says what it compared and ends with the counts

The first lines name the base commit and what was compared: Rust functions with tests or assertions, snapshots, configured data files. An empty report must not read as "no check of any kind was lost".

The last line of the text report holds the count of each kind, zeros included. Renamed tests are counted apart, since they are no finding. The JSON output carries the same counts.

More limits for the README: tests in other languages, doc tests, a check made only with `expect_err` or `panic!` that a remaining test drops, and point 5 unless it is built.

## 5. To try, then decide with the owner: fewer cases in a test's table

Many tests loop over a literal table of cases with one assertion inside. Taking a case out changes neither the name nor the number of assertions. In a rough count over 132 finished changes of a real repository, 25 tests in 12 changes had a shorter table; of seven read by hand, six had really lost cases.

Try whether a shorter array literal inside a test, and fewer `#[case]` attributes, can be reported without many false reports. Show the owner the counts and let the owner decide whether it goes into the first release.
