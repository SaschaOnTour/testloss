#!/usr/bin/env bash
# Builds the package as crates.io gets it and runs the tests in it, so that whoever unpacks it can.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

target=${CARGO_TARGET_DIR:-target}
rm -rf "$target"/package/testloss-*
# What is not committed yet belongs to the change that is checked.
cargo package --locked --allow-dirty --no-verify
crate=("$target"/package/testloss-*.crate)
# Cargo gives every file in it the same date of 2006. With that, a later run would take what was built for an
# earlier package to be up to date, and test that one. So they get the date of now.
tar --extract --touch --gzip --file "${crate[0]}" --directory "$target/package"
cd "${crate[0]%.crate}"
CARGO_TARGET_DIR=../tested cargo test --locked
