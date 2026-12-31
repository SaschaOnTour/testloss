#!/usr/bin/env bash
# Proves the contracts of small functions over all inputs up to a length, with Kani 0.69.0:
#   cargo install --locked kani-verifier@0.69.0 && cargo kani setup
# A proof that does not end in time counts as failed.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
timeout "${1:-600}" cargo kani --output-format terse
