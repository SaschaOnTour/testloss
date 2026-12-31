# What must always hold

Each rule comes from the build order (`AUFTRAG.md`, `NACHTRAG.md`, `NACHTRAG-2.md`) or from the owner's later word, and not from the
code. Its ID stands at the code that keeps it and at a test that would fail without it; `scripts/check_docs.py`
sees to both.

"Check" means a function that is a test or holds an assertion.

| ID | Rule | Source |
|---|---|---|
| INV-1 | Every check of the older revision is still there, renamed or vanished, and is counted once. | build order: a vanished test is reported; addition 1: the unit of comparison |
| INV-2 | A loss is never made up for by something new, except by a rename as INV-11 has it. | build order, table: "test deleted, unrelated test added" |
| INV-3 | The order of files and functions decides nothing. | build order: moved or split is no loss |
| INV-4 | Formatting and comments decide nothing. | build order: moved unchanged is no loss |
| INV-5 | A tree compared with itself has lost nothing. | build order: nothing else is reported |
| INV-6 | Exit code 0 means a finished comparison without findings, 1 one with findings, 2 everything else. | build order: exit codes |
| INV-7 | Text in strings and comments is never read as code. | build order, table: strings, raw strings, comments |
| INV-8 | A file, revision or configuration that cannot be read ends the run with its name and the cause. | build order: never a silent pass |
| INV-9 | The report says what was compared, what the configuration names in vain, and when the change touched the configuration itself. | addition 1, point 4, and addition 2, point 3: "nothing lost" can be told from "nothing read" |
| INV-10 | The only program started is `git`, nothing is written, and no network is used. | build order: runtime |
| INV-11 | A rename names a new check that holds every assertion of the old one, and no assertion of a new check stands for two old ones. | build order: "all its assertions stand in one new test" |
| INV-12 | A finding with counts counts less after than before. | build order: "fewer"; addition 2 |
| INV-13 | A test that still stands there but no longer runs is a loss, and so is an assertion that is no longer reached. Of several ways to a test the best one counts. | build order: "newly ignored tests"; owner's word of 2026-12-31 |

## Contracts

The rules that one function can keep stand there as `#[requires]` and `#[ensures]`. They are
checked in every build, the released one included: a broken one ends the run with exit code 2
(INV-6). Tests, fuzzing and the proofs with Kani run against these same contracts. ADR 3 says which
crate checks them and why, ADR 8 how the gate sees to it that they are there and say something.

| Function | Requires | Ensures | Rule |
|---|---|---|---|
| `compare::compare` | | equal trees give no finding and no rename; a check whose name is gone is reported | INV-1, INV-5 |
| `compare::fates` | | each old check has one fate | INV-1 |
| `pairing::pair` | | nobody is dropped or doubled; somebody is left over on one side at most | INV-1 |
| `renames::find` | | renamed and gone make up the vanished; the new one holds each assertion of the old one | INV-1, INV-11 |
| `Successors::of` | | the call that is named is not the vanished one itself | INV-2 |
| `tables::fewer` | | the count falls; fewer `#[case]` of a test are named | INV-12 |
| `losses::of_pair` | | an unchanged function has lost nothing; counts fall; each way in which it became weaker is named | INV-5, INV-12 |
| `losses::vanished_test` | fewer of the name than before | | INV-12 |
| `source::taken_in` | | each root is taken in, and so is what a file of the result takes in, at least as well as it stands there | INV-13 |
| `files::losses` | | no more findings than old files, and one for each if none is left; counts fall | INV-2, INV-12 |
| `files::snapshots` | | nothing is reported only if each body still stands somewhere | INV-2 |
| `files::snapshot_body` | | the end of the file; only a whole header is cut off | INV-9 |
| `Multiset::shared` | | not more than either side holds | INV-11 |
| `Multiset::remove` | | whether there was one; one less if so, otherwise none | INV-11 |
| `Counts::of` | | the counts add up to the findings, and so do those of each language | INV-9 |
| `LeftOut::or_worse` | | nothing is better than the worse of the two | INV-13 |
| `source::functions` | | no function is dropped, and none runs in a file that does not | INV-1, INV-13 |
| `blobs::contents` | | one file for each blob asked for | INV-8 |

### Without a contract

Every other function of `src/domain` that is seen outside its module, and why it has none.
`scripts/check_docs.py` asks for the one or the other. "Asked by a contract" means that the function
is itself what a contract asks; `src/domain/tests/contracts.rs` holds those against right and wrong
results.

| Function | Why |
|---|---|
| `compare::accounts_for_all_gone` | Asked by a contract. |
| `Count::fell` | Asked by a contract. |
| `files::all_bodies_stand` | Asked by a contract. |
| `files::is_header` | Asked by a contract. |
| `finding::adds_up` | Asked by a contract. |
| `finding::all_fell` | Asked by a contract. |
| `losses::names_what_became_weaker` | Asked by a contract. |
| `Multiset::holds` | Asked by a contract. |
| `Multiset::len` | Asked by a contract. |
| `renames::holds_all_assertions` | Asked by a contract. |
| `source::is_complete` | Asked by a contract. |
| `files::data` | Hands over to `files::losses`, which has one. |
| `Function::is_check` | One expression, which a contract could only repeat. |
| `Function::saying` | One expression, which a contract could only repeat. |
| `LeftOut::always` | Builds a value and decides nothing. |
| `losses::vanished_helper` | Builds a value and decides nothing. |
| `pairing::texts` | One expression, which a contract could only repeat. |
| `Successors::among` | Only collects what `Successors::of` looks up, which has one. |
