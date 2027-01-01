# What must always hold

Each rule comes from the build order (`AUFTRAG.md`, `NACHTRAG.md`, `NACHTRAG-2.md`) or from the owner's
later word, and not from the code. Its ID stands at the code that keeps it and at a test that would
fail without it; `scripts/check_docs.py` sees to both.

"Check" means a function that is a test, holds an assertion or has a contract.

| ID | Rule | Source |
|---|---|---|
| INV-1 | Every check of the older revision is still there, renamed, changed or vanished, and is counted once. | build order: a vanished test is reported; addition 1: the unit of comparison |
| INV-2 | A loss is never made up for by something new, except by a rename as INV-11 has it. | build order, table: "test deleted, unrelated test added" |
| INV-3 | The order of files and functions decides nothing. | build order: moved or split is no loss |
| INV-4 | Formatting and comments decide nothing. | build order: moved unchanged is no loss |
| INV-5 | A tree compared with itself has lost nothing. | build order: nothing else is reported |
| INV-6 | Exit code 0 means a finished comparison without findings, 1 one with findings, 2 everything else. | build order: exit codes |
| INV-7 | Text in strings and comments is never read as code. | build order, table: strings, raw strings, comments |
| INV-8 | A file, revision or configuration that cannot be read ends the run with its name and the cause. | build order: never a silent pass |
| INV-9 | The report says what was compared, what the configuration names in vain, and when the change touched the configuration itself. What only the older configuration names is compared all the same, and so is what only the new one excludes. Each tree is read in the languages its own configuration gives its files. | addition 1, point 4, and addition 2, point 3: "nothing lost" can be told from "nothing read" |
| INV-10 | The only program started is `git`, nothing is written, and no network is used. | build order: runtime |
| INV-11 | A rename names a new check that holds every assertion of the old one, and no assertion of a new check stands for two old ones. If others that are still there hold the same, it has nearly the body of the old one too. | build order: "all its assertions stand in one new test"; ADR 10 |
| INV-12 | A finding with counts counts less after than before. | build order: "fewer"; addition 2 |
| INV-13 | A test that still stands there but no longer runs is a loss, and so is an assertion that is no longer reached. Of several ways to a test the best one counts. | build order: "newly ignored tests"; owner's word of 2026-12-31 |
| INV-14 | A condition of a contract that is gone, or no longer checked wherever it was, is a loss, and so is a duty that callers did not have in some build. Only the builds count in which the function is there before and after. | owner's word of 2027-01-01 |

## Contracts

The rules that one function can keep stand there as `#[requires]` and `#[ensures]`. They are
checked in every build, the released one included: a broken one ends the run with exit code 2
(INV-6). What is marked "in tests" is a `#[test_ensures]`: it holds everything against everything,
which would take too long in a large repository (ADR 8). Tests, fuzzing and the proofs with Kani run against these same contracts. ADR 3 says which
crate checks them and why, ADR 8 how the gate sees to it that they are there and say something.

| Function | Requires | Ensures | Rule |
|---|---|---|---|
| `Ways::truth` | | it has a value only if the code goes on with just that one | INV-13 |
| `Ways::leaves_out` | | always if no run goes on so, never if each that goes on does | INV-13 |
| `Ways::without` | | none of them is left, and nothing else is gone | INV-13 |
| `Ways::opposite` | | the other value; it goes on and ends elsewhere as before | INV-13 |
| `Ways::or_those_of` | | each way of both and no other | INV-13 |
| `Ways::ends_elsewhere` | | the code does not go on; the other ways stay | INV-13 |
| `Ways::choice` | | the ways of the branch that is taken, or of both, beside those in which the condition itself ends | INV-13 |
| `Ways::only_if` | | these if so, and else none | INV-13 |
| `Ways::and` | | the second part counts only where the first holds | INV-13 |
| `Ways::or` | | the second part counts only where the first does not hold | INV-13 |
| `Ways::then` | | it goes on only if both do, and with the value of the second | INV-13 |
| `Ways::repeats` | | it goes on only behind the last round or a `break`, and a `return` leaves it | INV-13 |
| `choice::branches` | | one answer for each branch; a body is left out at least as far as its condition; one body at most always runs | INV-13 |
| `choice::of_branches` | as many conditions as branches | it goes on only if a branch that can be taken does, or if none needs to be taken | INV-13 |
| `Reach::enter` | the other thing holds around it | from there on it is as said | INV-13 |
| `Reach::leave` | a stretch is open | from there on it is as around that stretch | INV-13 |
| `course::stretch` | | what holds around it holds again behind it | INV-13 |
| `course::alone` | | what ran before it is as it was | INV-13 |
| `course::next` | | nothing behind an end changes how the code ended; what holds around it holds again | INV-13 |
| `compare::compare` | | equal trees give no finding and no rename; of each name as many checks are reported as gone as there are fewer functions; a changed case names what it became | INV-1, INV-5 |
| `fates::fates` | | each old check has one fate; none is called gone that stands in a free new one under another name | INV-1 |
| `fates::in_order` | | nobody is dropped; sorted by what they are, and by the line only where that is the same | INV-3 |
| `fates::free` | | only checks, and no more than are new; in tests: all that stand for no old one, and no others | INV-2 |
| `pairing::pair` | | nobody is dropped or doubled; somebody is left over on one side at most; as many as can be are paired with their own body | INV-1 |
| `pairing::related` | | nobody is dropped or doubled; each two have the same body or share an assertion, and no two that are left do | INV-1 |
| `renames::find` | | renamed and gone make up the vanished; the new one holds each assertion of the old one, and as often as all it stands for do together; none that is called gone has its body or all its assertions in a new one that no rename names, unless others hold them too and the body is another | INV-1, INV-11 |
| `Known::hold_all_of` | | in tests: whether one of them asserts all that this one does, if that is anything | INV-11 |
| `renames::perhaps` | | the one that is named holds all the vanished one asserted; in tests: none is named only if there is none | INV-11 |
| `successors::successors` | | an answer for each; what is named is a call of another name, and none is named twice; in tests: only what shares an argument of its own or is enough alike is named, and whoever gets none left none such free | INV-1, INV-2 |
| `likeness::likeness` | | a hundred if they are the same and only then, and nothing if they share no word | INV-11 |
| `Lexicon::of` | a likeness that says something | that one is asked for, and each piece has a size; in tests: each word stands where it is, as often as it is there | INV-11 |
| `Lexicon::alike` | | in tests: all that are so much alike and no others, the most alike first | INV-11 |
| `tables::fewer` | | the count falls; fewer `#[case]` of a test are named | INV-12 |
| `losses::of_pair` | | an unchanged function has lost nothing; counts fall; each way in which it became weaker is named | INV-5, INV-12 |
| `Condition::truth` | | it has a value only if the build in which every name is set and the one in which none is agree with it | INV-13 |
| `Condition::truth_in_tests` | | the same for builds of the tests, and always a value if it names nothing | INV-13 |
| `Condition::implies` | | always of itself; not if one of those two builds has the first and not the second | INV-14 |
| `Condition::leaves_out` | | never where it holds in all builds of the tests, always where it holds in none | INV-13 |
| `Condition::how_often_in` | | always and never where that is so in all builds of the tests | INV-13 |
| `condition::often` | | always if it holds in each run, and never only if it holds in none | INV-13 |
| `Clause::is_among` | | always if the very same one is there | INV-14 |
| `contract::asks_more_of_callers` | | only if a `requires` came that was not there as it stands | INV-14 |
| `contract::is_the_same` | | always for one that has the same body or stands in the same place | INV-14 |
| `contract::weakened` | | it says so whenever one is no longer checked wherever it was, or callers have a new duty, and never without naming what | INV-14 |
| `losses::vanished_test` | fewer of the name than before | | INV-12 |
| `source::taken_in` | | each root is taken in, at least as well as it stands there | INV-13 |
| `source::for_functions` | | no use of a file leaves it out less than the result | INV-13 |
| `source::uses` | | what a file takes in, looked for as on that way to it, is among them, at least as well as the file stands there, and so is each root | INV-13 |
| `source::parts` | | each file that a part means is there, and none runs better than the one that takes it in | INV-13 |
| `Part::place` | | the file is one of those that there are, and of the places for the way the file itself was taken in | INV-13 |
| `source::by_path` | | each file is there | INV-13 |
| `files::losses` | | no more findings than old files, and one for each if none is left; counts fall | INV-2, INV-12 |
| `files::snapshots` | | nothing is reported only if each body still stands somewhere | INV-2 |
| `files::snapshot_part` | | no line of a text ends as on Windows; where none did it is the body | INV-2 |
| `files::data` | | nothing is reported only if each line still stands somewhere | INV-2 |
| `files::snapshot_body` | | the end of the file; only a whole header is cut off, and only one that insta wrote | INV-9 |
| `files::split_header` | | what is split and the two lines around it are the whole file; the file begins with such a line and ends with the rest | INV-9 |
| `files::is_binary` | | a zero byte parts the content in two | INV-12 |
| `files::position` | | what is wanted stands there, and nowhere if there is no place | INV-12 |
| `files::text` | | only what is binary has none, and a text with a zero byte is not made out of one without; a text marked as UTF-16 always has one, and one marked as UTF-8 is what follows the mark | INV-12 |
| `Multiset::contain` | | only if all of them have a counterpart | INV-11 |
| `matching::matched` | | each place goes to one, who wished for it; whoever gets none wished for no free one | INV-11 |
| `joins::extended` | each that is named holds all the vanished one asserts; the claims are among them | nobody who had a claim as given by its body loses it, and there are no fewer; each new one holds what all it stands for assert together | INV-11 |
| `joins::groups` | | no place fits someone in two of the groups; whoever fits anywhere is in one | INV-11 |
| `Joins::take_what_is_free` | | whoever is left finds nothing free | INV-11 |
| `Joins::gains_one` | | more have a claim than before if it says so, and as many if not | INV-11 |
| `Joins::settles_at` | | where there is no way, as many have a claim as before; where there is one, it has the claim to that place in the end | INV-11 |
| `Joins::make_room` | it has no claim | it has the place, and who went for it has none and was not settled; or as many have a claim as before | INV-11 |
| `Joins::take_back` | | whoever had to go has the place again | INV-11 |
| `Joins::claim` | all it asserts is free there | it has the place, and so much less is free | INV-11 |
| `Joins::give_up` | it has the place | it has none, and what it asserts is free again | INV-11 |
| `Multiset::meets` | | one of the things is in both | INV-11 |
| `Multiset::add` | | as many more as were put in, and all of them are there | INV-11 |
| `Multiset::take_out` | | of each as many fewer as were to go, and no more than were there | INV-11 |
| `Multiset::shared` | | not more than either side holds | INV-11 |
| `Multiset::remove` | | whether there was one; one less if so, otherwise none | INV-11 |
| `Role::of` | | a test is called one, and nothing else is | INV-9 |
| `Counts::of` | | the counts add up to the findings, and so do those of each language | INV-9 |
| `Function::saying` | | some only if one of the assertions says it | INV-12 |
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
| `files::all_lines_stand` | Asked by a contract. |
| `renames::nobody_is_overlooked` | Asked by a contract. |
| `files::is_header` | Asked by a contract. |
| `finding::adds_up` | Asked by a contract. |
| `finding::all_fell` | Asked by a contract. |
| `losses::names_what_became_weaker` | Asked by a contract. |
| `contract::are_shown_in` | Asked by a contract. |
| `contract::asks_for_less` | Asked by a contract. |
| `Multiset::counts` | Hands out what is there and decides nothing. |
| `Multiset::count` | Asked by a contract. |
| `Multiset::holds` | Asked by a contract. |
| `Multiset::len` | Asked by a contract. |
| `renames::holds_all_assertions` | Asked by a contract. |
| `matching::nobody_stands_before_a_free_place` | Asked by a contract. |
| `renames::none_is_claimed_twice` | Asked by a contract. |
| `source::is_complete` | Asked by a contract. |
| `Condition::holds_if` | Asked by a contract. |
| `Condition::named` | Builds a value and decides nothing. |
| `Condition::and` | Builds a value and decides nothing. |
| `Condition::and_all` | Builds a value and decides nothing. |
| `Condition::or` | Builds a value and decides nothing. |
| `Condition::opposite` | Builds a value and decides nothing. |
| `Function::is_check` | One expression, which a contract could only repeat. |
| `LeftOut::always` | Builds a value and decides nothing. |
| `losses::vanished_helper` | Builds a value and decides nothing. |
| `pairing::is_related` | Asked by a contract. |
| `pairing::said` | Hands out what stands in a function, which a contract could only repeat. |
| `pairing::texts` | One expression, which a contract could only repeat. |
| `fates::by_name` | Only sorts by name what `compare::compare` is given, which has one. |
| `Known::of` | Only collects what `renames::find` looks up, which has one. |
| `likeness::words` | One expression, which a contract could only repeat. |
| `Ways::holds` | Asked by a contract. |
| `Ways::fails` | Asked by a contract. |
| `Ways::breaks` | Asked by a contract. |
| `Ways::leaves` | Asked by a contract. |
| `Ways::passes` | Asked by a contract. |
| `Reach::new` | Builds a value and decides nothing. |
| `Reach::is_reached` | Asked by a contract. |
| `Reach::gets_to` | Asked by a contract. |
| `Course::new` | Builds a value and decides nothing. |
| `joins::holds_what_it_stands_for` | Asked by a contract. |
| `joins::nobody_finds_room` | Asked by a contract. |
| `joins::no_place_is_wanted_twice` | Asked by a contract. |
| `pairing::state` | One expression, which a contract could only repeat. |

Of the trait `Follow`, `only_if` only passes on what `stretch` keeps, and `course` is what a reader brings along.
