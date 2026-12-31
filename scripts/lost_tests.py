#!/usr/bin/env python3
"""Asks for a reason for each test and assertion that was lost since a revision: lost_tests.py REV

The reasons stand in docs/lost-tests.md, one line each. Only lines that the revision does not have
count, so an old reason covers no new loss. Whether a reason is true is for the review to say.

Two versions of testloss look: the one at hand, and the one of the revision. A change that breaks
how losses are found could hide its own from the first, but not from the second."""
import io
import json
import os
import pathlib
import subprocess
import sys
import tarfile
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

REASONS = "docs/lost-tests.md"
SETTINGS = "testloss.toml"
HEADING = "\n## Entries\n"
BETWEEN = " | "
OLDER = pathlib.Path("target/older")
FOUND_OR_NOT = (0, 1)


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


def either(new, old):
    """The findings of the version at hand, and those that only the older one has."""
    known = Counter(map(described, new))
    only_old = []
    for finding in old:
        if known[described(finding)]:
            known[described(finding)] -= 1
        else:
            only_old.append(finding)
    return new + only_old


def findings_of(status, report, version):
    """The findings of a run. One that failed is a loss too: nobody knows what it would have found."""
    if status in FOUND_OR_NOT:
        return json.loads(report)["findings"]
    return [{"kind": "run_failed", "name": None, "file": version, "count": None}]


def bytes_of(command, env=None):
    run = subprocess.run(command, stdout=subprocess.PIPE, env=env, check=False)
    if run.returncode != 0:
        sys.exit(f"{' '.join(command)} ended with {run.returncode}")
    return run.stdout


def output(command):
    return bytes_of(command).decode()


def look(program, revision):
    """Runs a testloss over the working tree: its exit status and its report."""
    run = subprocess.run([program, "--base", revision, "--format", "json"], stdout=subprocess.PIPE, check=False)
    return run.returncode, run.stdout.decode()


def at_hand():
    bytes_of(["cargo", "build", "--quiet", "--locked"])
    return "target/debug/testloss"


def older(revision):
    """The testloss of the revision, built once for each commit."""
    commit = output(["git", "rev-parse", "--verify", f"{revision}^{{commit}}"]).strip()
    program = OLDER / commit / "testloss"
    if not program.exists():
        OLDER.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=OLDER) as folder:
            with tarfile.open(fileobj=io.BytesIO(bytes_of(["git", "archive", commit]))) as files:
                files.extractall(folder, filter="data")
            built = (OLDER / "build").absolute()
            # A newer compiler may warn of code that was clean when it was written.
            env = {name: value for name, value in os.environ.items() if name != "RUSTFLAGS"}
            bytes_of(["cargo", "build", "--quiet", "--locked", "--manifest-path", f"{folder}/Cargo.toml",
                      "--target-dir", str(built)], env)
            program.parent.mkdir(exist_ok=True)
            # Under its name only when it is whole, so that a run cut short leaves no half of it.
            os.replace(built / "debug/testloss", program)
    return str(program)


def text_at(revision, path):
    """The file in the revision, or nothing if it is not there."""
    is_there = output(["git", "ls-tree", "--name-only", revision, "--", path])
    return output(["git", "show", f"{revision}:{path}"]) if is_there else ""


def text_now(path):
    file = pathlib.Path(path)
    return file.read_text(encoding="utf-8") if file.exists() else ""


def main(revision):
    with ThreadPoolExecutor() as both:
        new, old = both.map(lambda program: look(program(), revision), (at_hand, lambda: older(revision)))
    if new[0] not in FOUND_OR_NOT:
        sys.exit(f"testloss ended with {new[0]}")
    findings = either(findings_of(*new, "testloss"), findings_of(*old, "older testloss"))
    settings_changed = text_at(revision, SETTINGS) != text_now(SETTINGS)
    try:
        faults, added = judged(findings, text_at(revision, REASONS), text_now(REASONS), settings_changed)
    except ValueError as fault:
        faults, added = [str(fault)], []
    print("\n".join(faults or added or ["no test and no assertion was lost"]))
    if faults:
        print(f"{REASONS} says how a reason is given. If a loss was not meant, bring the test back.")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
