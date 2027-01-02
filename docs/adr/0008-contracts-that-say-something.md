# 8. The gate asks for contracts, and measures what they notice

Enforced by: `scripts/check_docs.py` (`reason_faults`), `scripts/mutants.py` (`BY_CONTRACTS`), `src/domain/tests/small_inputs/mod.rs` (`every_two_small_trees_keep_the_contracts_of_the_comparison`)

## Context

This code is written by agents. A broken contract is to reach the agent while it builds, and not
first the user of the program. In a language such as Rattle the compiler proves each contract. Rust
has no such compiler, and Kani did not come to an end over maps and strings (ADR 3).

Which function had a contract was left to whoever wrote it. When it was measured for the first time,
the contracts noticed 22 of 53 faults built into their own functions. Most of what they let pass was
the worst kind: a loss that is found and not reported.

## Decision

- Each function of `src/domain` that is seen outside its module has a contract, or a reason why not
  in `docs/invariants.md`.
- `small_inputs` calls the domain with every input up to a size. It asserts nothing about a
  result, so only a contract can end it.
- The gate builds faults into the domain and counts how many of them this run notices. Fewer than
  `BY_CONTRACTS` of a hundred is red. A contract that is taken out or made to say less shows there, and
  testloss names it (ADR 9).
- What a contract asks through a function of its own is held against wrong results in `contracts.rs`.

## Consequences

"Every input up to a size" is no proof: a fault that needs three functions of one name is not seen.
The contracts are not to notice everything. A rename that is missed is reported as a loss, which is
too much and not too little, and only the tests know better. A contract that repeats its function
would raise the number and find nothing.

The contracts stay in the released program. There they stop a run rather than let it report wrong.

A search that uses an index can miss something, and only the plain way, each against each, shows it.
That is too slow for the released program, so such a condition is a `#[test_ensures]`, and what it
asks is said in `src/domain/tests/plain.rs` without the index. It is no contract that repeats its
function, since it is written another way, and the table of `docs/invariants.md` marks it.
