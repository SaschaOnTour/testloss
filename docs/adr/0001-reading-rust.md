# 1. Rust is checked with syn and read from its tokens

Enforced by: `rustqual.toml` (`parser_only_in_its_adapter`), `src/cli/tests/rust_reading.rs` (`functions_in_proptest_are_tests`)

## Context

The build order leaves the parser to a trial on real code. Four ways were tried with 8 threads on
the files of two repositories (3,301 and 807 files) and on 12,000 files of published crates.

| Way | 3,301 files, 20 MB | 12,000 files, 145 MB | valid files refused | sees into `proptest!` |
|---|---|---|---|---|
| `syn` tree | 144 ms | 1,036 ms | few | no |
| `syn` as a check, tokens for the rest | 158 ms | 1,203 ms | few | yes |
| `ra_ap_syntax` tree | 137 ms | 962 ms | 82 | no |
| `tree-sitter-rust` tree | 299 ms | 2,914 ms | 871 | no |

A tree holds the body of a macro as tokens. Tests in `proptest!` and assertions in any macro would
need a second reader beside the tree, with rules of its own.

## Decision

`syn` says whether a file is Rust. What it holds is read from the tokens of `proc_macro2`, with the
same few rules everywhere. Strings are single tokens and comments are none, so neither can be taken
for code.

Which places are ever reached is read from the tree, since only that knows where an expression ends
and which part of it runs when. A first version told that from the tokens as well, and each review
found forms of `if`, `match` and `&&` it did not know. The tree only answers this one question, by
places in the file. Where a macro holds statements or expressions, they are read in the same way, and
what it holds otherwise counts as reached.

## Consequences

A test that a macro puts together from pieces is not seen. Brackets nested deeper than 1,000 are an
error, since reading them takes stack.
