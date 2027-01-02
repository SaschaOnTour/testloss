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

An entry holds for the change that adds it. The gate looks at a longer history in stretches, each up
to the next commit that added an entry, so a later change can move the file without making an old
entry wrong. After its change an entry is a record, which stays as it is and covers no later loss.
What turns out to be wrong in one is put right below, under "Corrections".

**For the review:** the gate sees that there is a reason, not that it is true. Whoever reviews a
change goes through each entry it adds, looks up the old test, and checks in the code what the
reason claims. The review is not done by whoever wrote the entry, person or agent. A reason that
does not hold is a finding that stops the change.

## Corrections

- `a_report_as_json.snap`: of what was renamed each has a `language` too, and not only a `role` more.
- `a_report_as_json.snap`, with the function whose contract lost a condition: every list of counts has a line
  `weaker_contract` more, also where it is 0.
- `an_assertion_about_constants_checks_nothing`: its 14 cases stand there with 16 more, not 15.

## Entries

- test_vanished | every_pattern_that_fits_no_file_is_pointed_out_in_order | tests/it/configuration.rs | now every_pattern_and_helper_that_is_named_in_vain_is_pointed_out_in_order, which expects the same list and the unused helper `f` in it
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_json.snap | each finding has a `role` more; nothing else in it changed
- fewer_assertions 2->1 | a_file_that_may_not_be_read_is_an_error | tests/it/errors.rs | the one on the exit code and the empty output now stands in the helper `closed`, which this test and the next one call
- test_vanished | an_assertion_about_constants_checks_nothing | tests/it/not_run/python.rs | its cases stand in tests/it/not_run/certain.rs, in the two tests an_assertion_in_python_that_holds_whatever_the_code_does_checks_nothing and an_assertion_in_python_that_can_fail_counts, with 15 more
- helper_vanished 1->0 | only_a_header_is_cut_off_a_snapshot | src/domain/proofs.rs | the proof is now that of split_header, which cuts; that only a header of insta goes is held against every small text in every_small_text_keeps_the_contract_of_the_snapshot_header
- fewer_assertions 1->0 | a_file_that_conftest_leaves_out_does_not_run | tests/it/not_run/conftest.rs | the one on a folder now stands in a_folder_that_conftest_leaves_out_does_not_run, beside one on twenty patterns
- fewer_assertions 1->0 | findings_and_renames | src/cli/tests/lines.rs | that the exit code fits the findings now stands in the helper `findings` of tests/it/support.rs, where a real run ends with one; this function only takes the JSON apart
- test_vanished | what_is_certain_is_what_holds_in_every_run | src/domain/tests/choice.rs | it tested `all` and `any`, which are gone; what took their place, `Ways::and` and `Ways::or`, is held against every run in two_pieces_end_as_their_runs_do, and `branches` in an_if_runs_and_ends_as_its_branches_say
- test_vanished | an_if_leaves_when_every_run_takes_a_branch_that_does | src/domain/tests/choice.rs | it tested `always_leaves`, which is gone; `of_branches` took its place and is held against every run in an_if_runs_and_ends_as_its_branches_say
- fewer_assertions 4->1 | no_way_to_hand_the_new_functions_out_gives_more_renames | src/domain/tests/renames.rs | the comparison stands in the helper `held_against_every_way`, where it now asks for the same number and not only for as many; the other two are calls of `asserting`, which only makes functions
- fewer_cases 14->12 | an_assertion_that_is_not_reached_checks_nothing | src/cli/tests/not_run/python.rs | the two that skip within an `if` stand in a_test_gives_itself_up_if_each_way_through_it_does, since such a test is now reported as one that does not run
- helper_vanished 2->0 | any | src/domain/choice.rs | the function is gone; `Ways::or` took its place, and two_pieces_end_as_their_runs_do holds it against every run
- helper_vanished 3->0 | always_leaves | src/domain/choice.rs | the function is gone; `of_branches` took its place, and an_if_runs_and_ends_as_its_branches_say holds it against every run
- weaker_contract gone: ensures((ret == Some(false)) == parts.contains(&Some(false))) gone: ensures((ret == Some(true)) == parts.iter().all(|part| *part == Some(true))) | all | src/cli/tests/property/joined.rs | it is another function of that name; the `all` of src/domain/choice.rs that had this contract is gone, `Ways::and` took its place, and two_pieces_end_as_their_runs_do holds it against every run
- weaker_contract gone: ensures(nobody_stands_before_a_free_place(&ret, askers, &wishes)) gone: ensures(ret.iter().all(|(asker, place)| wishes(*asker).contains(place))) new: ensures(ret.iter().all(|(asker, place)| rounds.iter().any(|round| wishes(round, *asker).contains(place)))) new: ensures(rounds.last().is_none_or(|last| nobody_stands_before_a_free_place(&ret, askers, |asker| wishes(last, asker)))) | matched | src/domain/matching.rs | wishes now come in rounds; with one round both say what they said, and with more a place is one of some round and nobody misses a free one of the last
- weaker_contract gone: ensures(ret.is_sorted_by_key(|function| &function.place)) new: ensures(ret.is_sorted_by_key(|function| content(function))) | in_order | src/domain/compare.rs | the file still comes first; within one the order now goes by what a function holds and only then by its line, so that tests which only change places are paired as before
- weaker_contract gone: ensures(ret.iter().zip(conditions).all(|(branch, holds)| *holds != Some(false) || branch.body == Ignored::Always)) new: ensures(ret.iter().zip(conditions).all(|(branch, ways)| ways.holds() || branch.body == Ignored::Always)) | branches | src/domain/choice.rs | a condition is now a `Ways`, whose `holds` is what `!= Some(false)` was: whether any run finds it true
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_json.snap | the sample has one function more, whose contract lost a condition: its finding, its count, and one more among the functions of both sides are new; nothing else in it changed
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_text.snap | the sample has one function more, whose contract lost a condition: its finding, its count, and one more among the functions of both sides are new; nothing else in it changed
- snapshot_changed | tests/it/snapshots/it__output__an_empty_report_says_what_was_compared.snap | the line of counts has `weaker contract: 0` more; nothing else in it changed
- helper_vanished 2->0 | covers | src/domain/contract.rs | the function is gone with the places it compared; `Condition::implies` took its place, and what_two_conditions_have_to_do_with_each_other_is_so_in_every_build holds it against every build
- weaker_contract gone: ensures(is_complete(&ret, sources, roots)) | taken_in | src/domain/source.rs | `ways` now does that work and has the condition; `best` keeps the best of its ways to each file and is held to that, and what was asked of the roots stands at `taken_in` still
- fewer_assertions 2->1 | a_file_that_a_run_begins_at_takes_in_others_from_elsewhere | src/domain/tests/taken_in.rs | the one that is left runs for three ways to the file, the two from before among them
- fewer_cases 4->2 | a_file_that_a_run_begins_at_takes_in_others_from_elsewhere | src/domain/tests/taken_in.rs | the folders of a module and the files that are expected stood in lists of their own; a part now has one folder only, and what is expected stands beside each of the three ways
- helper_vanished 2->0 | best | src/domain/source.rs | `uses` now keeps what stands in a file apart from what it takes in, so there is nothing left to choose from; `for_functions` has the condition that no single way is better than the result
- helper_vanished 2->0 | ways | src/domain/source.rs | now `uses`, held to the same two conditions, where a file counts for each way in which its own parts are looked for
- weaker_contract gone: ensures(source.parts.iter().filter_map(|part| part.place(is_root, all)).all(|place| ret.keys().any(|(file, _)| file == place))) new: ensures(source.parts.iter().filter_map(|part| part.place(is_root, all)).all(|place| ret.contains_key(&(place.clone(), For::ItsFunctions)))) | parts | src/domain/source.rs | it asks for more: the file has to be there for its functions, and not only for one of the ways to it
- weaker_contract gone: ensures(ret.is_none() -> is_binary(content)) new: ensures(content.strip_prefix(UTF8_MARK).is_some_and(|rest| !is_binary(rest)) -> ret.as_deref() == content.strip_prefix(UTF8_MARK)) new: ensures(is_utf16(content) -> ret.as_ref().is_some_and(|text| text.len() <= 3 * (content.len() / 2 - 1))) new: ensures(ret.is_none() == (is_binary(content) && !is_utf16(content))) | text | src/domain/files.rs | the same condition now holds in both directions: a text is missing only if the content is binary, and then always unless it is marked as UTF-16
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_json.snap | only the new kind `case_changed` with its count of 0 came in; every other line is as it was
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_text.snap | only the new kind `case changed` with its count of 0 came in; every other line is as it was
- snapshot_changed | tests/it/snapshots/it__output__an_empty_report_says_what_was_compared.snap | only the new kind `case changed` with its count of 0 came in; every other line is as it was
- weaker_contract gone: ensures([&ret.0, &ret.1].iter().all(|fates| renames::nobody_is_overlooked(&fates.gone, &fates.renamed, &checks(fates.new.iter().copied())))) new: ensures([&ret.0, &ret.1].iter().all(|fates| renames::nobody_is_overlooked(&fates.gone, &fates.renamed, &checks(fates.new.iter().copied()), &known(names, &ret.0, &ret.1)))) | fates | src/domain/fates.rs | it asks for less on purpose: a new test that only holds a common assertion and has another body is no rename any more (ADR 10)
- weaker_contract gone: ensures(nobody_is_overlooked(&ret.gone, &ret.pairs, new)) new: ensures(nobody_is_overlooked(&ret.gone, &ret.pairs, new, known)) | find | src/domain/renames.rs | it asks for less on purpose, as for `fates` above (ADR 10)
- weaker_contract gone: ensures(ret.as_ref().is_none_or(|now| now.name != gone.name)) | of | src/domain/compare.rs | `Successors::of` is now the function `successors`, which has the same condition for each call; this is another `of`
- helper_vanished 1->0 | sharing_a_rare_word | src/domain/likeness.rs | the filter it was is gone: `Lexicon::alike` counts the shared words of all pieces, and its own contract asks for all that are alike
- test_vanished | only_who_has_one_of_the_rarest_words_is_looked_at | src/domain/tests/likeness.rs | it held that filter, which is gone
- weaker_contract gone: ensures(ret.is_sorted_by_key(|place| Reverse(likeness(&words(code), &self.pieces[*place])))) gone: ensures(ret.iter().all(|place| likeness(&words(code), &self.pieces[*place]) >= self.least)) new: test_ensures(super::tests::plain::are_alike(&ret, self, &words(code))) | alike | src/domain/likeness.rs | on purpose: to work out each likeness once more took most of the time of a large change, so only tests do it, and there it asks for more: all that are alike, no others, and in order (ADR 8)
- test_vanished | parentheses_and_cases_can_stand_sixteen_deep | src/cli/tests/shell/mod.rs | now parentheses_can_stand_sixteen_deep_and_cases_six: a `case` within six others is refused on purpose, since each level doubles the time of the parser (ADR 5)
- snapshot_changed | tests/it/snapshots/it__output__a_report_as_json.snap | only `schema` went from 1 to 2, since `case_changed` takes cases that were counted as `test_vanished`; every other line is as it was
