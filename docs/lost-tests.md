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

