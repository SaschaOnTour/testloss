# Run over finished changes

The build order asks for a run over the finished changes of real repositories, with a sample read by
hand in both directions. This is the last one, of 2027-01-01, with the program as it stands in this
revision. One repository is `rustqual`. The other one is private, so its code is not shown here.

A change is one commit on the main branch, or several in a row for the same issue. For each the program
compared the tree before it with the tree after it.

| | private | `rustqual` |
|---|---|---|
| changes | 368 | 57 |
| with a finding | 151 | 24 |
| that could not be compared | 0 | 0 |
| renames | 122 | 40 |

| Finding | Rust | Python | Shell |
|---|---|---|---|
| test vanished | 1,970 | 56 | 181 |
| asserting helper vanished | 25 | 1 | |
| test ignored | 3 | | |
| fewer assertions | 224 | 2 | |
| weaker assertions | 48 | 1 | |
| fewer cases | 39 | not read | not read |

108 snapshots changed as well. Half of the runs took less than 0.6 seconds, and the slowest 1.7, with
four side by side.

## A second count

The names of the tests in both trees were counted once more by other means, and the difference was
held against the vanished and the renamed tests: Rust with a regular expression for `#[test]` and its
like, Python with its own `ast`, shell with another parser.

| | gone by the second count | reported | missed | without cause |
|---|---|---|---|---|
| Rust | 2,053 | 2,127 | 0 | 0 |
| Python | 57 | 57 | 0 | 0 |
| Shell | 180 | 181 | 0 | 0 |

Where the two differ, each case was looked up, and it was the second count that was wrong:

- In 23 changes in Rust it does not know the functions whose name begins with `test_` and that have no
  attribute, which are the members of shared suites.
- One test in Rust stood in a raw string.
- In two changes in shell it does not see a call behind a variable, as in `CWD=x expect pass "…"`.

## A sample by hand

Of the kinds that a count by name cannot check, 16 findings in Rust were drawn at random: 5 with fewer
cases, 5 with weaker assertions and 6 with fewer. In all of them the code had lost just what the report
says. Four of the assertions that became weaker are as strict as before, since `assert_eq!(n, 0)`
became `assert!(x.is_empty())` or the like. The finding asks for a look and is no verdict.

## What it does not show

The repositories were written by few people and in one style. In Python and shell there were too few
findings to say how often a report is wrong. The random changes of `src/cli/tests/property` stand in for
that: there it is known what was done to each test.
