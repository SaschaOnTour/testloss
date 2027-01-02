# 5. Python is read with Ruff's parser, shell with Brush's

Enforced by: `rustqual.toml` (`python_parser_only_in_its_adapter`), `src/cli/tests/shell/nesting.rs` (`parentheses_can_stand_sixteen_deep_and_cases_six`)

## Context

The parsers were tried on real files: 1,160 files of Python from its standard library, pytest and a
project, and 1,670 shell scripts from git, bats, nvm, shunit2, oh-my-bash and that project. What is
valid was asked of `python3` and of `bash -n`.

| Python | right | refused though valid | time |
|---|---|---|---|
| `ruff_python_parser` 0.0.25 | 1,160 | 0 | 136 ms |
| `tree-sitter-python` 0.25 | 1,160 | 0 | 1,238 ms |
| `rustpython-parser` 0.4 | 1,153 | 7 | 714 ms |

| Shell | right | refused though valid | accepted though not | time |
|---|---|---|---|---|
| `brush-parser` 0.5 | 1,668 | 1 | 1 | 289 ms |
| `shuck-parser` 0.2 | 1,667 | 1 | 2 | 207 ms |
| `rable` 0.2 | 1,666 | 3 | 1 | 160 ms |
| `tree-sitter-bash` 0.25 | 1,641 | 27 | 2 | 1,367 ms |

The one script that `shuck-parser` refuses is a test script of 7,900 lines. The one that
`brush-parser` refuses has a `case` within `$(…)`, where it takes the `)` of a pattern for the end.

## Decision

Ruff's parser and its generator, which writes code in one way whatever its layout was. Ruff calls
these crates internal and may change them with each release, so their version is fixed.

Brush's parser. Bats is turned into shell line by line, as bats does it.

## Consequences

The oldest Rust is that of these crates, 1.98.

Brush's parser takes twice as long for each further `(` or `case` that is never closed. Forty of
them would keep the program busy for good, so more than sixteen open at a time are an error. Of a `case`
it reads the last branch twice, with all that stands in it, also where the script is right and only has no
`;;` there. So no more than six of the sixteen may be a `case`. In 12,755 scripts of a Linux system none stood
deeper than three.

It also takes the `esac )` of a `( case … ;; esac )` for one more pattern, so that the `case` never ends for it.
It is given the script without the last `;;`, which says the same and leaves all else in its place.
Python's brackets are limited to a depth of 1,000 as those of Rust are.

A `case` within `$(…)` has to be written with `(a)` for its patterns, which every shell reads as
`a)`. Otherwise the file is an error, and the message says so.

A shell test that is a call within `$(…)` is not read. A failure counted there is lost to the
script anyway.
