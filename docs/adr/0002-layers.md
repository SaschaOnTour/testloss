# 2. Domain, ports, use case and adapters are layers

Enforced by: `rustqual.toml` (`[architecture.layers]`)

## Context

What counts as a loss is the heart of the program and has to be understood and tested without git,
parsers or output. Languages are added one after the other.

## Decision

From the inside out: `domain` (what a loss is), `ports` (what has to come from outside), `app` (the
one use case), `adapters` (git, one reader for each language, the threads they run on, settings, report). Each layer knows
only those further in. Adapters do not know each other. `cli` puts the parts together and may know
all of them.

The comparison runs once for each language, so the domain knows no language's rules and a test in
one never stands for a test in another.

## Consequences

A new language is a new adapter and one line in `cli`. The promises of the build order are rules as
well: only one file may start a program, nothing may use the network or write a file, and nothing
may panic on purpose.
