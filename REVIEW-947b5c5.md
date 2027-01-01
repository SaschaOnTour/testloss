# testloss 0.1.0 follow-up review

Reviewed `947b5c52aa0dd3be9ade594bb05eab2e169882dc` on 2027-01-01. The comparison starts at `bd1acd0` and includes `a50e7da` and `947b5c5`. The requirements come from AUFTRAG.md, NACHTRAG.md and NACHTRAG-2.md, with the later additions taking precedence. The additional behavior assessed here comes from README.md and docs/invariants.md, especially INV-3, INV-7, INV-8, INV-11 and INV-13. Paths and line numbers refer to the reviewed commit. IDs below are local to **followup.py**.

**Recommendation — hold release.** Start with P1 and P7, two regressions where pytest skips a test and the CLI returns 0. S4 accepts an invalid file, R8 misses a newly ignored test, and C1 misses a target disabled by Cargo. The gate also rejects the two commits together even though the reasons pass for each separately. I found no reason to revert the broad changes. The previous concrete examples are resolved, subject to one correction to my own test.

## What passed and what the numbers mean

| Check | Result |
|---|---|
| Rust suite, locked and offline | 306 unit and 41 integration tests passed |
| Python tests of the scripts | 38 passed |
| Property tests with PROPTEST_CASES=2000 | Four passed in a separate run, already part of the 306 |
| Earlier CLI suite, debug and release | 51/52 as originally written, 52/52 after correcting my Bats expectation |
| Earlier runner comparisons | 21 repeated with Cargo, pytest and Bash. See verify.log |
| New targeted CLI comparisons | 50 run in both profiles. Findings, rename names and statuses agreed between profiles |
| Nix quick gate in a clean clone | Green against HEAD^ including package tests. Red against bd1acd0 only for the reasons check |
| Constructor benchmark, 2,000 ordinary functions named new | 26,280 KiB peak child RSS against 151,124 KiB previously. Single local samples |

The new suite deliberately targets suspected corner cases. Of 50 probes, 21 returned 0 where I expected a finding, one returned 0 where I expected a syntax error, and nine returned 1 where I expected no finding. The other 19 met the status expectation. Several probes share a cause. These are review expectations, including the ambiguities and documented boundary C4 below. They do not measure error rates on real repositories. Four cases went from the expected status at bd1acd0 to a different one here — P1, P7, R4 and C2.

**Correction to the previous report.** Bats 1.14.0 rejects `@test "x" { echo " {"; }` when gathering tests. My original S3 expected a vanished test based on the apparent shell syntax. Status 2 is correct for that input. The tab variant is valid and now works. Only that one expectation changed in regressions.py. The original replay logs, both fixtures and bats.log are included.

The earlier Git, settings, report, packaging and ordinary-function scaling issues have concrete improvements. The corrected replay covers unreadable paths, links, effective settings notices, exclusions, snapshots, duplicate names and the original language cases. The JSON snapshot now records roles on findings and language and role on renames. The property oracle checks rename endpoints and the generator includes initially ignored tests and moves combined with other changes. The release workflow now uses manual dispatch, with publishing restricted to main. Repository permissions and the identity of people able to dispatch were outside this review.

## 1. Findings to fix first

### P1 and P7 — two silent Python regressions

* **P1** — In src/adapters/python_source/marks.rs:118–128,165–168, `condition` reads only argument zero or the keyword. Add `@pytest.mark.skipif(False, True, reason="x")` to a passing test. Pytest 9.2.0 reports one skipped. The previous CLI reported `test_ignored` and the current CLI returns 0. A single false condition correctly stays quiet and a single true one is reported (P9 and P10). Evaluate all positional conditions for pytest skipif with OR semantics. Preserve the separate signatures of unittest and xfail. Test a false condition followed by an unknown one as well.
* **P7** — In src/adapters/python_source/walk.rs:223–242, a body that gives up is marked ignored and traversed with its assertions retained. In src/domain/losses.rs:101–112, only tests can produce the ignored finding. Put `pytest.skip("x")` before the only assertion of a helper called by a test. Pytest changes from one failure to one skip. The previous CLI reported `fewer_assertions check`. Now the caller looks unchanged, the helper keeps its count, and the CLI returns 0. Preserve the existing single ignored finding for a test. In helpers count only reachable assertions, including any before the skip, or report a distinct helper loss. Cover a helper with assertions on both sides of the skip.

### S4 — invalid shell input passes silently

In src/adapters/shell_source/parse.rs:64–82, any word equal to `case` suppresses a parse error in the whole substitution. Bash 5.3 rejects `echo $(echo case; if)` with status 2. Testloss returns 0. Replace the argument `case` with `word` and testloss correctly names the file with status 2 (S4c). There is no case statement here. The documented exception for ambiguous case patterns does not explain this result. Recognize actual grammar in the exceptional path and propagate unrelated errors. Add tests for an invalid file in each revision, including a quoted substitution.

### R7 and R8 — a Rust test disappears or becomes ignored

* **R8** — Start with `#[cfg(unix)] #[test]` and add `#[cfg_attr(unix,ignore)]`. Cargo on Linux changes from one executed test to one ignored test. On all other targets the test was already absent. The CLI returns 0. In src/adapters/rust_source/attributes.rs:27–35,95–104 and src/domain/losses.rs:101–112 both states collapse to the same conditional value. Retain the presence predicate and ignore predicate separately. At minimum detect a new ignore matching the condition under which that test exists. Also check the complementary predicate, which should do nothing.
* **R7** — Replace `#[test]` by two `cfg_attr` test attributes gated by independent features a and b. Cargo with neither enabled runs zero tests. The CLI returns 0. In src/adapters/rust_source/attributes.rs:40–46, any two surviving test attributes are assumed to cover every build. Treat multiple conditional attributes as conditional unless their disjunction is known to hold. Keep a complementary pair as a passing control.

### C1 — Cargo disables a binary target and testloss misses it

For package `app` with `src/bin/app.rs` and no `src/main.rs`, add `[[bin]]`, `name="app"` and `test=false` without a path. Cargo loses the only listed test. Testloss returns 0. In src/adapters/rust_source/manifest.rs:119–132,233–243, a binary named like the package is assigned only to src/main.rs. Match against the files actually present, including src/bin/app.rs and src/bin/app/main.rs. Test the equivalent positive and negative variants with explicit paths.

### R6 — an unrelated macro can stand in for a deleted test

Two modules export different macros named `assert_valid`. One checks a predicate and the other its negation. Delete the failing test calling `a::assert_valid!()` and add a differently named passing test calling `b::assert_valid!()`. The CLI reports a rename and returns 0. In src/adapters/rust_source/items.rs:192–200 and walk.rs:85–94,208–220 only the final identifier reaches the assertion key. Keep the written path in the comparison key as for receiver calls. Continue using the final component to decide whether it is an assertion. This example needs no macro expansion or inference of expected values.

## 2. Additional runner-confirmed behavior

The following IDs expand on the README promises about reachability, collection and Cargo. Each has a complete fixture in followup.py. For Rust execution fixtures, `ok()` deliberately returns false so a failing test demonstrates that the assertion ran.

| IDs | Location | Observation and proposed regression test |
|---|---|---|
| R1, R1c | src/adapters/rust_source/items.rs:66–93 | Under `#[cfg_attr(test, cfg(any()))]` Cargo never executes the assertion. The CLI detects the loss for `assert!` but misses it for `std::assert!`. The intermediary tokens discard every pending condition except literal cfg. Carry the effective cfg through the statement. This predicate is always false during tests. |
| R2, R11, P8 | src/adapters/rust_source/walk.rs:72–96 and src/adapters/python_source/walk.rs:147–156 | The right side of Rust `false && …` or `true \|\| …`, and Python `False and assert_ok()`, is still counted. In all three fixtures failures become passes with CLI 0. Track short-circuit evaluation for known boolean operands. Preserve checks on the evaluated left side and under unknown conditions. |
| R3 | src/adapters/rust_source/flow.rs:17–46 | `#[allow(unreachable_code)] return;` before the assertion makes the failing test pass with CLI 0. The return is hidden behind the attribute. Recognize statement attributes while preserving conditional compilation. |
| R4, R12, R13 | src/adapters/rust_source/branches.rs:25–45,65–71 and flow.rs:30–46 | `if { false } {return;}` before a still-failing assertion produces a new false alarm in this revision. Conversely `if { false } {assert!(ok());}` passes and the loss is missed. The first brace is treated as the branch and the next as an independent block. Parse the condition boundary before interpreting the branch. R12 exercises the true case. |
| C2, C3 | src/adapters/rust_source/files.rs:75–87 and walk.rs:239–247 | Cargo still lists the test after using `path="src//lib.rs"` or adding the trailing comma in `include!("other.rs",)`. Both get a spurious ignored finding. C2 was quiet before. Normalize repeated separators in relative paths, and permit the optional comma. |
| C4 | src/adapters/rust_source/manifest.rs:94–105 | A workspace member explicitly names `../checks.rs` as a test target. Setting test=false removes it in Cargo and gives CLI 0. The early return precedes looking for explicit targets. README.md already excludes files with no package above them. This is a documented boundary, though the explicit manifest provides enough information to handle it. |
| P3, P4 | src/adapters/python_source/aliases.rs:15–39 and marks.rs:24–45 | A class-local `from unittest import skip as disabled` on a method is missed. So is a module-level alias for pytest.mark.skip rebound to a lambda **after** decorating the test. Both tests are skipped. Resolve class-body imports for decorators and evaluate aliases in source order. Keep the method body's scope separate. |
| P2, P5, P6 | src/adapters/python_source/marks.rs:63–93,118–150 | A local identity decorator named skip, restoring `test_a.__test__=True` after False, and module-level `if False: pytest.skip(...)` each produce a spurious ignored finding. Pytest passes all three. Check the binding, take the last definite assignment for each attribute and exclude unreachable statements. |
| S1, S11 | src/adapters/shell_source/flow.rs:41–44,119–129 and parts.rs:56–83 | `if exit 0; then run ok; fi` never calls the configured helper. Neither does `echo ok && exit 0 \|\| exit 0` followed by a call, for either outcome of echo. CLI 0 in both. Keep termination separate from a boolean status through conditions and short-circuit chains. S2, S5 and S10 are passing controls. |
| S3 | src/adapters/shell_source/commands.rs:21–33,43–46 | Replace the last call of test_a with `echo '$(test_a)'`. Bash prints literal text and testloss still infers a call. The first substring resembling a substitution is used regardless of quotation. Use quote-aware substitution boundaries. A double-quoted equivalent really does call the function. |

## 3. Matching and data

### M2, M3 — order changes the verdict on a merge

In src/domain/renames.rs:88–97,116–153,164–179, one-to-one matching is followed by assigning unclaimed assertions to further old tests. There is no reassignment when that second step gets stuck. Each letter below represents one distinct assertion on a function call.

| Old test | Assertions | Valid successor |
|---|---|---|
| a | x, y | e with x, y, z, v |
| b | x, z | d with x, y, z, w |
| c | y, w | d with x, y, z, w |

This assignment uses every claimed occurrence only once. The CLI chooses a → d and b → e, then reports c vanished. Swapping the new names alone makes it report all three renames (M2c). M3 and M3c use two functions named `same` in different modules. Reordering just the module declarations flips status 1 to 0. This violates INV-3. Reconsider earlier choices in small ambiguous groups when an otherwise valid merge is left unmatched. Add permutations and assertion multiplicity to the oracle.

**M1** is an independent ambiguity. Two identical bodies, one ignored, are renamed. The CLI pairs the old active test with the ignored successor and reports a new ignore despite the available state-preserving assignment. Cargo runs one test and ignores one in both trees. The previous fix for same-name moves uses state in src/domain/pairing.rs:69–77. Apply a similar tie-breaker in renames.rs when body, place and call evidence tie. The intended individual identities cannot be proved from identical bodies.

### T1 — a shorter Rust table disappears from the report

In src/domain/tables.rs:27–39, the first old table takes the last candidate tied on overlap. Change `[1,2]` and `[2,3,4,5]` to `[1,6]` and `[2,3,4]`. The small old table has one row in common with each new table. It takes the second one and the larger old table has no overlap left. CLI 0. Swap only the order of the new loops (T1c) and the CLI reports fewer cases. Prioritize unambiguous larger overlaps or maximize the sum of shared rows for a one-to-one assignment. This is the additional table feature of NACHTRAG §5.

### D1 and D2 — boundaries of the file heuristics

* **D1** — A BOM-marked UTF-16 file matching test_data drops from two lines to one. The CLI returns 0. The UTF-8 control reports the loss. In src/domain/files.rs:191–194,229–251 any zero byte makes a file binary. README.md:93 promises text in any encoding. Handle known BOMs before binary classification, or narrow the documented promise to the actual encoding assumptions.
* **D2** — A generic snapshot containing `---`, `source:old`, `---`, `keep` on separate lines can change to `source:new` silently. In src/domain/files.rs:162–175 a prefix alone qualifies it as insta metadata, even without the separator space of an insta field. The original two-rule example is fixed. Require a plausible field boundary after the key and preserve doubtful content. Generic snapshots deliberately using the same metadata format as insta remain ambiguous.

## 4. Gate and loss ledger

**The comparison range matters.** These three checks ran on clean local clones. There are no local release tags.

| Base | End | Result |
|---|---|---|
| bd1acd0 | a50e7da | scripts/lost_tests.py accepts the six entries, mid.log |
| a50e7da | 947b5c5 | Quick gate accepts the seventh entry, quick-head.log |
| bd1acd0 | 947b5c5 | Quick gate fails only the reasons check, gate.log |

The entry for `a_file_that_conftest_leaves_out_does_not_run` records tests/it/not_run/conftest.rs. After the move the net finding identifies src/cli/tests/not_run/conftest.rs. In scripts/lost_tests.py:39–63 the exact path is part of the key. One reason appears superfluous and one is missing. The same issue arises conceptually for a count that falls twice across a release. The ledger contains two deltas and the comparison sees one.

CI uses the PR base in .github/workflows/ci.yml, and .github/workflows/release.yml:29–37 uses the last matching tag or HEAD before the first release. This is a demonstrated failure for a PR spanning both commits. For later releases the same failure depends on the selected tag. A first release falling back to HEAD checks no historical losses. Define the unit of approval consistently. For a ledger of historical approvals, validate reasons at their recorded revision boundaries and separately show the aggregate release report. Keep checks for missing, stale and duplicate reasons inside each approval interval. Merely changing the old path would break the earlier comparison.

### Independent check of all seven new entries in docs/lost-tests.md

| Line | Assessment |
|---|---|
| 31 | The replacement in tests/it/configuration.rs:70 keeps the notice checks and adds the unused helper f. |
| 32 | The JSON change is justified. The explanation is incomplete. In the renamed array the snapshot also gains language and role, beyond role on each finding. |
| 33 | tests/it/errors.rs:97–113 checks status 2 and empty stdout in closed. The original test calls it and checks the diagnostic. |
| 34 | The old 14 Python examples remain. The two lists in src/cli/tests/not_run/certain.rs:122–143,173–198 contain 13 and 17 cases, respectively. That makes **16** additional examples. The ledger says 15. The historical path existed in a50e7da. |
| 35 | src/domain/proofs.rs now covers the split with a 12-byte bound. src/domain/tests/small_inputs.rs:197–216 exercises snapshot_body on 29,524 short strings and 9,331 line combinations. This is a change in proof scope. Both the header contract and implementation reuse is_from_insta, so D2 still needs an independent expected value. |
| 36 | The folder assertion appears in its own test at src/cli/tests/not_run/conftest.rs:50 with the positive and negative pattern groups. The range failure above concerns its path. |
| 37 | tests/it/support.rs:103–109 checks the real status against whether findings are present. src/cli/tests/lines.rs now takes the report apart in memory. The end-to-end status assertion applies to callers of Repo::findings. |

### Coverage and evidence still worth adding

* In src/cli/tests/property/dialects.rs:62–86,92–124 the assertion text includes a unique test ID. This is useful for tracking moves. Add a second generator with a small shared assertion pool, several checks merging into one, ambiguous state ties, table permutations and combinations of skip conditions. The current generator cannot reproduce M2 and M3 by construction.
* docs/evaluation.md reports 368 private and 57 rustqual changes, timings, a second count by name for each language, reconciliation of discrepancies, 39 findings for fewer cases, and a random sample of 16 Rust findings. This is useful evidence. The checked-in report does not give both shell replacement counts requested in NACHTRAG-2 §2, or a separate hand sample of missed and reported Python and shell behavior beyond the name comparison. The final crate search and owner decisions cannot be verified from these files. I did not repeat the private evaluation.
* The full mutation gate, fuzzing, Kani proofs, macOS, oldest compiler and hosted GitHub release jobs were not run in this review. No publication or source edits were made.

## Reproduction

The companion archive is `testloss-review-947b5c5.zip`. Run the following in a clean checkout of 947b5c5 with the archive extracted outside the checkout. Adjust the archive directory and pytest executable as needed. The scripts use temporary Git fixtures. The permission probe needs an ordinary unprivileged user. Local versions were Rust 1.100.1, Git 2.56.1, pytest 9.2.0, Bash 5.3.20 and Bats 1.14.0 on Linux.

```bash
review=/absolute/path/to/extracted/archive
cargo test --locked --offline
PROPTEST_CASES=2000 cargo test --locked --offline property
python3 -m unittest discover -s scripts -p '*_test.py'
cargo build --release --locked --offline
python3 "$review/regressions.py" target/release/testloss
CARGO_TARGET_DIR="$(mktemp -d)" PYTHONDONTWRITEBYTECODE=1 python3 "$review/verify.py" target/release/testloss pytest
python3 "$review/followup.py" target/release/testloss pytest
python3 "$review/scale.py" target/release/testloss 2000
nix develop -c scripts/gate.sh --quick --base HEAD^
nix develop -c scripts/gate.sh --quick --base bd1acd0
```

followup.py returns 1 for differences from review expectations. Supply the older executable as the optional third argument for the last column in results.log. Each row gives the real runner's before and after results, expected testloss status, current result and optional earlier result. A Cargo status of 101 with a FAILED test summary is deliberate in the failing-assertion fixtures. C1–C4 use the Cargo test list. For S4 and S4c the runner is bash -n. Compare debug.log with results.log for profile parity. The original regression script is included under original/ for the one-line expectation diff.
