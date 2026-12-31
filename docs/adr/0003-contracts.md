# 3. Contracts are written with the crate `contracts`

Enforced by: `src/domain/tests/mod.rs` (`a_contract_is_checked_in_this_build`), `scripts/check_docs.py` (`contract_faults`)

## Context

The invariants are to stand at the functions that keep them and to be checked while the program
runs. Three crates were tried on this code, with seven faults built in on purpose.

| | `contracts` 0.6.11 | `upcheck` 0.1.0 | `anodized` 0.11.0 |
|---|---|---|---|
| checks in a release build | yes | yes | only with a compiler switch, silently not without it |
| faults stopped, of 7 | 6 | 6 | not tried, for the reason above |
| oldest Rust | 1.77 | 1.98 | not looked at |
| age | since 2019 | one release | several |
| with Kani | its checks are plain `assert!`, so Kani proves them as they are | has forms of its own for Kani | no link found |

The seventh fault reported moved snapshots as deleted. That breaks no contract; only tests find it.

`contracts` and `upcheck` are written the same way, so a change of mind costs one line in each file.

## Decision

`contracts`. A broken contract ends the run with exit code 2, never with a report.

## Consequences

Contracts hold what is true of every input, tests hold what is right for a single one; the faults
show that both are needed. Kani proves the contracts of small functions over bytes. For functions
over maps and strings it did not end within three minutes, so these are left to random tests.
