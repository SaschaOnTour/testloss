# 6. A lost test needs a reason, and the review checks it

Enforced by: `scripts/gate.sh` (`scripts/lost_tests.py`), `scripts/lost_tests_test.py` (`test_a_loss_without_a_reason_is_a_fault`)

## Context

`testloss` cannot know whether a loss was meant, and has no comment that silences a finding. A gate
that only shows the losses stays green, and what is green is not read. A gate that is red at every
loss could never let a test go.

## Decision

The gate asks for a reason for each loss, in `docs/lost-tests.md`. Only entries that the change adds
count, each for one loss with its counts, and one that fits no loss is red as well. So nothing can
be allowed in advance, and the file needs no cleaning up. A change of `testloss.toml` needs a reason
too, since it can take files out of the comparison.

Two versions of `testloss` look at the change: the one at hand, and the one of the revision it is
compared with. A change that breaks how losses are found, and drops the test that would show it,
could hide that from the first. The second does not know the change. What only one of them finds
needs a reason too, and so does a run of the older one that fails.

A reason names a loss as it was found at the time, and a later change can move the file or go on
with the test. So a longer history is judged in stretches, each up to the next commit that changed the
file, with the two versions of its ends. What was green when it was written stays green. What is lost
over the whole of it is shown beside that and turns nothing red.

A pull request is tested as a merge of its branch into the base. Seen from there its commits are one
step, so the stretches follow the branch, from where it began to its last commit. A branch that took in the
base midway has commits from before that, which are judged against the newer base; rebase such a one.
What only the merge itself lost, by the way a conflict was solved, belongs to no commit of the branch. It stands in
the list of all that is lost since the base, which is for the review and turns nothing red. If that list cannot be
made, the gate is red. What was changed in the working tree since the merge is a stretch of its own.

The file belongs to the gate. `testloss` does not read it, and its report always shows every loss.

## Consequences

An agent can write a reason that is not true. The gate makes the loss visible, in one place of the
diff, and the review has to check the claim against the code. That holds only if someone other than
the writer reviews.

A snapshot or a data file has no counts for what changed in it, so one entry covers every change of
that file within the same change.
