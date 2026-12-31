#!/usr/bin/env bash
# Starts a test program for turtles. A mutant can make a test allocate without end, which would
# take the machine down before any time limit, so memory has one of its own.
ulimit -c 0 || exit 97
ulimit -d $((1024 * 1024)) || exit 97
echo 1000 >/proc/self/oom_score_adj || exit 97
# What a mutant leaves in the temporary or the home folder must not fail a later test, or the
# mutant of that one would pass as caught.
own=$(mktemp -d "${TMPDIR:-/tmp}/t.XXXXXX") || exit 97
mkdir "$own/home" || exit 97
export TMPDIR=$own HOME=$own/home
# Waiting for the disk could push a mutant over its time, and that counts as caught.
[[ -f ${LIBEATMYDATA:-} ]] && export LD_PRELOAD=$LIBEATMYDATA
exec "$@"
