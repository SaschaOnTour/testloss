# 9. A contract is compared condition by condition

Enforced by: `src/cli/tests/contracts/mod.rs` (`a_contract_that_says_less_is_reported_with_what_changed`), `src/cli/tests/property/contracts.rs` (`a_contract_is_weaker_where_a_condition_is_gone_or_a_duty_of_the_caller_is_new`), `scripts/lost_tests.py` (`contract`)

## Context

`#[requires]`, `#[ensures]` and `#[invariant]` check the program as assertions do. An agent whose change
breaks a contract can make it ask for less instead, and then everything is green. The share of faults that
the contracts notice (ADR 8) falls by so little then that the gate lets it pass.

Whether one condition asks for more than another cannot be told in general.

## Decision

- A contract is the set of its conditions. What `&&`, a comma or another attribute joins counts one by one,
  in any order. `a -> b && c` is `a -> b` and `a -> c`, and `|ret| a && b`, as `kani` has it, is `|ret| a`
  and `|ret| b`. Further inside, as in `a || b` or in an `if`, nothing is taken apart.
- A function without a body, as in a trait, can have a contract too, but is never a test.
- A condition that is gone is a loss, also one of `requires`: a function may well be right for more than
  before, but a check that was there is made no more, and the finding is a question and no verdict.
- A condition has to be checked in each build in which it was. `debug_ensures` is one under
  `cfg(debug_assertions)`, `test_ensures` one under `cfg(test)`, and `kani::ensures` one under `cfg(kani)`, so
  the conditions of a build are compared as such (`src/domain/condition.rs`) and not by their names. Tests are
  taken to have debug assertions. Builds without tests count too: a contract under `cfg(not(test))` is one that
  the program of the user keeps.
- A method belongs to what its `impl` or `trait` is for, as a function does to its module. Otherwise a namesake of
  another type, often with the same body, would take its place. The type as it is written goes first, with its
  path and arguments, and then its name alone, since a type may move or get another parameter. An `#[invariant]` at an `impl` is one of each
  method with `self`, as `contracts` has it.
- Only the builds count in which the function is there before and after. With more names in the conditions than
  can be tried it is not certain that one holds wherever another does, and then the change is reported. What did
  not change needs no such answer.
- A new `requires` is a loss, since callers have to see to more. So is one that is checked in more builds than
  before, since the callers in those did not have to see to it. A new `ensures` or `invariant` is none.
- A condition that was changed is one that is gone and one that is new. The report shows both as they stand
  in the file.
- A new duty of the caller needs more than the name to say that it is the same function: its place, its body, or
  something that both check.
- A function with a contract is a check like one that asserts. If it is gone it is reported, unless another
  one holds all that it held.
- A reason in `docs/lost-tests.md` names the conditions, so it covers no other change of the same contract.

## Consequences

A condition that was only put in other words is reported, as `x > 0` that became `0 < x`. So is one that
became stricter without the old one in it, as `ret < 99` that became `ret < 10`.

What a condition asks through a function is not followed: `is_sorted(&ret)` stays what it is when `is_sorted`
asks for less. For this project the small inputs and the wrong results in `contracts.rs` see to that (ADR 8).

What switches the checks off for a whole crate is not seen, such as `disable_contracts` of `contracts`.
