#!/usr/bin/env python3
"""Asks for a reason for each test and assertion that was lost since a revision: lost_tests.py REV

The reasons stand in docs/lost-tests.md, one line each. Only lines that the revision does not have
count, so an old reason covers no new loss. Whether a reason is true is for the review to say."""
import json
import pathlib
import subprocess
import sys
from collections import Counter

REASONS = "docs/lost-tests.md"
SETTINGS = "testloss.toml"
HEADING = "\n## Entries\n"
BETWEEN = " | "


def split(entry):
    """What was lost, and why."""
    lost, _, reason = entry.rpartition(BETWEEN)
    if BETWEEN not in lost or not all(part.strip() for part in entry.split(BETWEEN)):
        raise ValueError(f"this is no entry of {REASONS}: {entry}")
    return lost, reason


def entries(text):
    """The lines below the heading; those above it are examples."""
    lines = text.partition(HEADING)[2].splitlines()
    return Counter(line[2:] for line in lines if line.startswith("- "))


def described(finding):
    """The finding as an entry names it. With other counts it is another loss, and needs a reason of its own."""
    count = finding["count"]
    counted = count and count["unit"] != "tests"
    kind = f"{finding['kind']} {count['before']}->{count['after']}" if counted else finding["kind"]
    name = " ".join((finding["name"] or "").split())
    return BETWEEN.join(part for part in (kind, name, finding["file"]) if part)


def judged(findings, old, new, settings_changed):
    """The faults, and the new entries. `old` and `new` are the texts with the reasons."""
    old, new = entries(old), entries(new)
    added = sorted((new - old).elements())
    given = Counter(split(entry)[0] for entry in added)
    lost = Counter(map(described, findings))
    if settings_changed:
        lost[f"settings_changed{BETWEEN}{SETTINGS}"] += 1
    return [
        *(f"no reason is given for: {loss}" for loss in sorted((lost - given).elements())),
        *(f"nothing was lost that fits: {loss}" for loss in sorted((given - lost).elements())),
        *(f"an old entry is gone: {entry}" for entry in sorted((old - new).elements())),
    ], added


def output(command, good=(0,)):
    run = subprocess.run(command, stdout=subprocess.PIPE, check=False)
    if run.returncode not in good:
        sys.exit(f"{' '.join(command)} ended with {run.returncode}")
    return run.stdout.decode()


def text_at(revision, path):
    """The file in the revision, or nothing if it is not there."""
    is_there = output(["git", "ls-tree", "--name-only", revision, "--", path])
    return output(["git", "show", f"{revision}:{path}"]) if is_there else ""


def text_now(path):
    file = pathlib.Path(path)
    return file.read_text(encoding="utf-8") if file.exists() else ""


def main(revision):
    run = ["cargo", "run", "--quiet", "--locked", "--", "--base", revision, "--format", "json"]
    report = json.loads(output(run, good=(0, 1)))
    settings_changed = text_at(revision, SETTINGS) != text_now(SETTINGS)
    try:
        faults, added = judged(report["findings"], text_at(revision, REASONS), text_now(REASONS), settings_changed)
    except ValueError as fault:
        faults, added = [str(fault)], []
    print("\n".join(faults or added or ["no test and no assertion was lost"]))
    if faults:
        print(f"{REASONS} says how a reason is given. If a loss was not meant, bring the test back.")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
