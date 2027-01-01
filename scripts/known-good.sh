#!/usr/bin/env bash
# Says `true` if every check has passed for exactly the files of this commit of `main`, in the pull request
# that brought it, and `false` in any other case. Whatever cannot be found out is `false`, so the
# checks then run once more.
#
#   scripts/known-good.sh OWNER/REPOSITORY COMMIT
set -uo pipefail
repository=${1:?the repository} commit=${2:?the commit}

is_known() {
  local number head passed
  number=$(gh api "repos/$repository/commits/$commit/pulls" \
    --jq "[.[] | select(.merge_commit_sha == \"$commit\")][0].number // empty") || return 1
  [[ -n $number ]] || return 1
  git fetch --quiet origin "pull/$number/head" || return 1
  head=$(git rev-parse FETCH_HEAD) || return 1
  # The pull request stood on the newest `main`, or what was checked was not what is there now.
  git merge-base --is-ancestor "$commit^" "$head" || return 1
  git diff --quiet "$commit" "$head" -- || return 1
  passed=$(gh api "repos/$repository/commits/$head/check-runs?check_name=Check" \
    --jq '[.check_runs[] | select(.app.slug == "github-actions") | .conclusion] | length > 0 and all(. == "success")') || return 1
  [[ $passed == true ]]
}

if is_known; then echo true; else echo false; fi
