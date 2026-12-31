#!/usr/bin/env bash
# Feeds the readers random bytes: scripts/fuzz.sh [SECONDS for each target, default 60]
# The seeds are this project's own files, so the search starts at real code.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../fuzz"
seconds=${1:-60}
targets=(rust_source python_source shell_source git_answers)

# seed TARGET ENDING: the files of the project with this ending are its first inputs.
seed() {
  mkdir -p "corpus/$1"
  while IFS= read -r file; do
    cp "../$file" "corpus/$1/${file//\//-}"
  done < <(cd .. && find src tests scripts -name "*$2")
}
seed rust_source .rs
seed python_source .py
seed shell_source .sh
mkdir -p corpus/git_answers
printf '100644 blob a\ta.rs\0H a.rs\0' >corpus/git_answers/lists

# libFuzzer needs switches that stable Rust keeps for its nightly.
export RUSTC_BOOTSTRAP=1
for target in "${targets[@]}"; do
  cargo fuzz build --sanitizer none "$target"
done
running=()
for target in "${targets[@]}"; do
  cargo fuzz run --sanitizer none "$target" -- "-max_total_time=$seconds" -rss_limit_mb=4096 -timeout=20 &
  running+=("$!")
done
for run in "${running[@]}"; do wait "$run"; done
