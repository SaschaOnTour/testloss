#!/usr/bin/env bash
# Everything that has to hold before a change is done. CI runs this very script, so the two cannot
# drift apart. Run it as `nix develop -c scripts/gate.sh`, or with the tools of CI on the path.
#
#   scripts/gate.sh             everything
#   scripts/gate.sh --quick     all but the mutants, for a look in between
#   scripts/gate.sh --base REV  asks for a reason for each test lost since REV (default: HEAD, if there is one)
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 2

mutants=true base=
while (($#)); do
  case $1 in
    --quick) mutants=false ;;
    --base) base=${2:?--base needs a revision}; shift ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done
[[ -n $base ]] || base=$(git rev-parse --verify --quiet HEAD || true)

# Lint switches from outside would hide findings under a green gate; CI has none.
unset CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS RUSTDOCFLAGS CARGO_ENCODED_RUSTDOCFLAGS \
  CARGO_BUILD_RUSTDOCFLAGS CLIPPY_CONF_DIR CLIPPY_ARGS RUSTC RUSTC_WORKSPACE_WRAPPER
export RUSTC_WRAPPER='' RUSTFLAGS=-Dwarnings INSTA_UPDATE=no

logs=$(mktemp -d) || exit 2
trap 'rm -rf "$logs"' EXIT
names=() pids=()

# Starts a step beside the others.
start() {
  local name=$1
  shift
  "$@" >"$logs/${#names[@]}" 2>&1 &
  names+=("$name") pids+=("$!")
}

# Waits for the steps started so far and stops the gate at a red one, after naming all of them.
finish() {
  local red=0 index
  for index in "${!pids[@]}"; do
    if wait "${pids[index]}"; then
      echo "ok   ${names[index]}"
    else
      red=1
      echo "RED  ${names[index]}"
      sed 's/^/     /' "$logs/$index"
    fi
  done
  names=() pids=()
  ((red == 0)) || { echo "The gate is red."; exit 1; }
}

# What was lost is shown under a green gate too, with the reasons, for whoever reviews the change.
lost() {
  python3 scripts/lost_tests.py "$base" | tee "$logs/lost"
}

# How many mutants were noticed, and how many only ran over their time, is worth a look each time.
mutants() {
  python3 scripts/mutants.py | tee "$logs/mutants"
}

# Cheap ones first, none of which builds the program.
start 'format' cargo fmt --check
start 'spelling' typos
start 'scripts' shellcheck scripts/*.sh
start 'workflows' actionlint
start 'tests of the scripts' python3 -m unittest discover --start-directory scripts --pattern '*_test.py'
start 'invariants and decisions' python3 scripts/check_docs.py
start 'unused dependencies' cargo shear
start 'dependencies' cargo deny --all-features check
finish

start 'clippy' cargo clippy --all-targets --locked
start 'documentation' env RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps --document-private-items --locked
# Without what an earlier run left, or removed code would still count.
start 'tests with coverage' cargo llvm-cov --json --output-path coverage.json nextest --locked
start 'index' ridx scip . --output index.scip
finish

# As crates.io gets it, and with its tests.
start 'package' scripts/package.sh
start 'rustqual' rustqual . --fail-on-warnings --coverage coverage.json --scip index.scip
if [[ -n $base ]]; then
  start 'reasons for lost tests' lost
else
  echo "skip reasons for lost tests: there is no commit to compare with"
fi
finish
[[ -n $base ]] && cat "$logs/lost"

if $mutants; then
  start 'mutants' mutants
  finish
  sed 's/^/     /' "$logs/mutants"
  echo "The gate is green."
else
  echo "Green so far. The mutants were left out, so this is not the whole gate."
fi
