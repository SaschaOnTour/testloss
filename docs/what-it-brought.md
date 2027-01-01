# What the means have brought

This program was written by an AI agent under a gate that an agent cannot talk its way out of. This is a look back
at which of the means found what, what each of them makes possible, and what none of them saw. It was written on
2027-01-01, after five outside reviews.

It is one project without a second one built otherwise to hold it against. What is counted here was counted, and
what is concluded from it is an opinion.

## Who found what

| Means | What it found here | What it cannot see |
|---|---|---|
| Contracts | In the fourth review an unchanged repository came out as changed. All tests were green, and the contract "what did not change has no loss" ended the run with an error. Without it the program would have reported a loss that there was not. | What nobody wrote down, and what is wrong in the condition itself. |
| Mutants | The most of all tools, in nearly every change: places that a test ran through and did not hold to anything. Closing one of the gaps brought out a real fault, a `self` that was not found behind `F: Fn(u8)`, so that a lost invariant went unreported. They also showed that the contracts noticed only 22 of 53 faults. | A case that neither the code nor a test thinks of. There is nothing there to change. |
| Random changes with `proptest` | No wrong result of the program that is on record. Where it failed for bats, its own expectation was wrong. | Forms of code that its generator does not write. |
| Fuzzing | No crash in the millions of inputs of the recorded runs. | A wrong answer. It only notices a crash or a run without an end. |
| Kani | No fault. It proves two functions over bytes. | The comparison itself: over maps and strings it came to no end. |
| rustqual | No wrong result. It found functions that did too much, files that grew too long and code without a test, each time while it was still easy to change. | Whether the code does the right thing. |
| `testloss` on itself | Every test, assertion and contract that got lost in a rebuild, so that each has a reason that the reviews checked. The older version of it beside the new one noticed a loss when the new one was broken on purpose. | The same as in any other project: its [limits](../README.md#what-it-does-not-find). |
| An agent that had not written the code | 15, 10 and 6 wrong results in three rounds after the first review, and later losses in the comparison of contracts that were kept quiet in quite ordinary code. | What it was not pointed at. |
| Reviews from outside | The most wrong results, in code for which our own gate had been green. See below. | What is rare enough not to come to mind. |

## The reviews

| Review | Inputs | Came out otherwise than expected | What became of it |
|---|---|---|---|
| first | 52, of which 46 were meant to fail | 46 | 45 mended, one expectation was withdrawn |
| second | 50 | 31 | all mended |
| third | 112 | 43 | 22 mended, 21 are limits |
| fourth | 120 | 52 | 29 mended, 23 are limits |
| fifth | the 334 from before | none that had been right | one rule of ours that the code did not quite keep, mended |

The inputs were chosen to fail, so these are no rates of error in daily use. In 425 real changes of two
repositories no lost test was missed ([evaluation](evaluation.md)).

Two things stand out. The inputs became rarer from one review to the next. And some of the worst faults came in with
repairs: two in Python before the second review, and the unchanged repository before the fourth. A repair needs the
same look as new code, and a new test for what it mends is not enough.

## What it makes possible

- **Large rebuilds in hours.** The conditions of a build, the classes of Python and the way files take each other in
  were each rebuilt as a whole. After each rebuild the real changes came out as before, or the difference was known
  by name. Without that, patching would have been the safer way each time.
- **An agent gets its answer while it builds.** A mutant that survives, a contract that broke or a loss without a
  reason names a file and a line. An agent can work with that alone. "Be careful" it cannot work with.
- **The easy way out is closed.** Deleting a test, weakening a contract, leaving out a check or lowering a
  threshold each shows up in the gate or in one place of the diff.
- **A wrong result turns into an error.** The contracts stay in the released program, so what nobody foresaw
  ends with exit code 2 and is not believed.
- **A review can look at what matters.** Style, coverage and lost tests were settled, so the reviewers spent their
  time on meaning.

## What it costs

- The whole gate takes 7 to 10 minutes on a machine with 20 cores, nearly all of it for the mutants. The quick one takes
  about 20 seconds.
- There is about as much test code as code of the program.
- turtles needed a patch of some 4,000 lines before its verdicts could be relied on, and still does.
- A measure can be wrong itself. Until the fourth review a fault counted as noticed when it only made a
  test slow, so a slower machine could turn the gate green.

## What we would take along

1. **Someone else has to look,** with the order to find a wrong result and not to confirm a right one. That
   found the most, and nothing else replaces it.
2. **Mutants,** since they say whether the tests are worth anything. Coverage was above 99 % while they still
   found gaps.
3. **Contracts at the narrow places,** where all results come through, and measured by what they notice alone. A
   contract that nobody measured noticed little.
4. **`testloss` itself,** since an agent that is to turn a gate green has a reason to remove what is red.
5. **Runs over real changes.** They tell a fault from a rarity, and show after a rebuild what became different.
6. **Structure as a rule in a file,** if agents write most of the code.

Fuzzing and random changes found no fault here. They are cheap all the same, and belong to anything that reads
files of others. Kani brought the least for its effort. It pays
where small functions work on numbers and bytes, and this program has few of those.

Compared with a language that proves its contracts, what is missing is certainty: "every input up to a size" is no
proof. But in the cases above the trouble was mostly that nobody had thought of the condition, and a compiler that
proves conditions does not think of them either.
