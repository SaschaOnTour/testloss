# Tests that were lost on purpose

The gate is red as long as a test or an assertion that is gone has no reason here. A loss that was
not meant gets no entry: the test comes back.

An entry is one line at the end of this file. The gate prints all of it but the reason:

```text
- test_vanished | rejects_empty | src/parse.rs | replaced by rejects_blank, which has "" among its cases
- fewer_assertions 5->3 | reads_all | tests/it/files.rs | the two on the order now stand in keeps_the_order
- settings_changed | testloss.toml | the files in examples/ are no tests of ours
- run_failed | older testloss | it cannot read the setting that this change adds
```

The gate asks two versions of testloss: the one at hand and the one before the change. What only the
older one finds needs a reason as well, or a change to testloss could hide its own losses.

A reason says where the same thing is checked now, or why it no longer has to hold. "Obsolete" or
"refactored" is none.

An entry holds for the change that adds it. After that it is a record, which stays as it is and
covers no later loss.

**For the review:** the gate sees that there is a reason, not that it is true. Whoever reviews a
change goes through each entry it adds, looks up the old test, and checks in the code what the
reason claims. The review is not done by whoever wrote the entry, person or agent. A reason that
does not hold is a finding that stops the change.

## Entries

- test_vanished | every_pattern_that_fits_no_file_is_pointed_out_in_order | tests/it/configuration.rs | now every_pattern_and_helper_that_is_named_in_vain_is_pointed_out_in_order, which expects the same list and the unused helper `f` in it
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_json.snap | each finding has a `role` more; nothing else in it changed
- fewer_assertions 2->1 | a_file_that_may_not_be_read_is_an_error | tests/it/errors.rs | the one on the exit code and the empty output now stands in the helper `closed`, which this test and the next one call
- test_vanished | an_assertion_about_constants_checks_nothing | tests/it/not_run/python.rs | its cases stand in tests/it/not_run/certain.rs, in the two tests an_assertion_in_python_that_holds_whatever_the_code_does_checks_nothing and an_assertion_in_python_that_can_fail_counts, with 15 more
- helper_vanished 1->0 | only_a_header_is_cut_off_a_snapshot | src/domain/proofs.rs | the proof is now that of split_header, which cuts; that only a header of insta goes is held against every small text in every_small_text_keeps_the_contract_of_the_snapshot_header
- fewer_assertions 1->0 | a_file_that_conftest_leaves_out_does_not_run | tests/it/not_run/conftest.rs | the one on a folder now stands in a_folder_that_conftest_leaves_out_does_not_run, beside one on twenty patterns
- fewer_assertions 1->0 | findings_and_renames | src/cli/tests/lines.rs | that the exit code fits the findings now stands in the helper `findings` of tests/it/support.rs, where a real run ends with one; this function only takes the JSON apart
