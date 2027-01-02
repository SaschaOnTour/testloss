# 10. A common assertion does not tell a rename

Enforced by: `src/domain/renames.rs` (`nobody_is_overlooked`), `src/cli/tests/common_assertions.rs` (`an_assertion_that_others_have_too_does_not_tell_a_rename`), `src/cli/tests/common_assertions.rs` (`a_test_with_a_common_assertion_is_known_by_its_body`), `src/cli/tests/shell/changed.rs` (`a_call_with_most_of_its_words_is_the_old_one`)

## Context

A new test was taken for a vanished one as soon as it held all its assertions. If that was only
`assert!(result.is_err())`, an unrelated new test fitted, and the loss was listed as "renamed, no
finding". A rename hides a loss, so a wrong one is worse than one that is missed.

The first proposal was a limit for how alike the two bodies are. It was held against the history of two
projects with 148 renames, and the doubtful ones were read. Likeness alone does not part them: a test
that was written anew around its assertion shares less than half its words with the old one, and two tests
of the same function with other data share four fifths.

## Decision

What a test asserts tells the rename if no other check that is still there holds all of it. If one
does, the bodies must have nine of ten words in common. All pairs above that limit were right, and below
it every second one was wrong. Checks that are gone themselves do not count, or a group of tests that is
renamed or joined together would be torn apart.

What is no rename by that, but holds all assertions, is named beside the loss as "perhaps now".

The call of a shell helper has no assertions. It is taken for an edited one if it shares an argument that
no third call holds, or eight of ten words. That limit is lower, since the edit stays a finding. A new call
that fits by an argument goes first, then one by its words. Of all pairs that fit the same way the most alike
goes first, and not the old call whose name comes first. Otherwise two expectations that changed places would
each be shown as the other one, and a call could be shown as what became of another one than its own.

## Consequences

Of the 148 renames 136 stayed. The other twelve are findings now: at least seven are other tests, and some
are tests that were written anew around a common assertion. These are reported though nothing is lost.
Of 269 vanished shell calls 182 are now "case changed" with both sides.
