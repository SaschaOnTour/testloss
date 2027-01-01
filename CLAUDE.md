# Working on testloss

`AUFTRAG.md` and the additions `NACHTRAG*.md` are the owner's build order. They decide what the
program does. `docs/invariants.md` says what must always hold, `docs/adr/` why things are as they are.

## Before a change is done

```bash
nix develop -c scripts/gate.sh           # the whole gate, 7 to 10 minutes
nix develop -c scripts/gate.sh --quick   # without the mutants, about 20 seconds, for in between
```

The gate is the one CI runs, beside the fuzzing and the proofs. It is red as long as a test or an
assertion that the change has lost has no reason in `docs/lost-tests.md`. First ask whether the loss
was meant at all.

Whoever reviews a change checks each entry it adds there against the code, and is not the one who
wrote it.

- `scripts/fuzz.sh 60` after a change to a reader or to how git's answers are read.
- `scripts/proofs.sh` after a change to a function that `proofs.rs` calls.

## Merging and releasing

Changes reach `main` by pull request only. A merge that brings a new version in `Cargo.toml` publishes it on
crates.io once everything has passed, so the version is raised only on the owner's word.

## Rules

- First the contract or the failing test, then the code. A rule that one function can keep stands
  there as `#[requires]` or `#[ensures]` and in the table of `docs/invariants.md`.
- A function of `src/domain` that is seen outside its module has a contract, or a reason in
  `docs/invariants.md` why not. The gate measures how many faults the contracts alone notice.
  `BY_CONTRACTS` in `scripts/mutants.py` is raised when that number rises, and never lowered.
- `rustqual.toml` is the architecture. A finding is fixed in the code. An allowance for rustqual,
  Clippy or the mutants needs the owner's word.
- Whatever keeps the comparison from being complete is an error with exit code 2 that names the
  file. Nothing is left out in silence, and nothing panics on purpose.
- Test names say what holds, not what is called.
- A test that only needs the files before and after stands in `src/cli/tests` and compares them in
  memory. `tests/it` starts the program and git, for what git, the disk and the command line have to
  do with. Each mutant runs the tests that reach it, so a test there costs minutes in the gate.
- A new language is an adapter that implements `SourceReader`, a rule in `settings` for its files, a
  line in `cli`, `RunRules` if other files say what a test run takes in, and its edges in
  `rustqual.toml`. It also needs a dialect in `src/cli/tests/property/dialects.rs` and a target in
  `fuzz/`.
- `ridx` answers questions about the code and serves as the language server.
