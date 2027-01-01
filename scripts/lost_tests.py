#!/usr/bin/env python3
"""Asks for a reason for each test and assertion that was lost since a revision: lost_tests.py REV

The reasons stand in docs/lost-tests.md, one line each. A reason names a loss as it was found when it
was written, and a later change can move the file or go on with the test. So the way from the revision to
the working tree, or to the end of a branch that is merged for a test, is judged in stretches, each up to
the next commit that added a reason, and in each only the reasons count that it added. Whether a reason is
true is for the review to say.

Two versions of testloss look at a stretch: the one at its end, and the one at its beginning. A change
that breaks how losses are found could hide its own from the first, but not from the second."""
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
from contextlib import contextmanager

REASONS = "docs/lost-tests.md"
SETTINGS = "testloss.toml"
HEADING = "\n## Entries\n"
BETWEEN = " | "
OLDER = pathlib.Path("target/older")
FOUND_OR_NOT = (0, 1)
# The end of the last stretch, which is no revision yet.
WORKING_TREE = None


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
    # One reason does not cover another change of the same contract.
    contract = finding.get("contract") or {"gone": [], "new": []}
    kind = " ".join([kind, *(f"{change}: {one}" for change in ("gone", "new") for one in contract[change])])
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


def found(status, report):
    """The findings of the version at hand, without which there is nothing to judge."""
    if status not in FOUND_OR_NOT:
        sys.exit(f"testloss ended with {status}")
    return findings_of(status, report, "testloss")


def bytes_of(command, env=None):
    run = subprocess.run(command, stdout=subprocess.PIPE, env=env, check=False)
    if run.returncode != 0:
        sys.exit(f"{' '.join(command)} ended with {run.returncode}")
    return run.stdout


def output(command):
    return bytes_of(command).decode()


def look(program, revision, folder):
    """Runs a testloss over the files in the folder: its exit status and its report."""
    command = [os.path.abspath(program), "--base", revision, "--format", "json"]
    run = subprocess.run(command, stdout=subprocess.PIPE, cwd=folder, check=False)
    return run.returncode, run.stdout.decode()


@contextmanager
def files_of(commit):
    """A folder with the files of the commit, in which git knows all revisions of this repository."""
    OLDER.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OLDER) as folder:
        bytes_of(["git", "clone", "--quiet", "--shared", "--no-checkout", ".", folder])
        # So that it knows a file as its own which its rules would leave out.
        bytes_of(["git", "-C", folder, "read-tree", commit])
        with tarfile.open(fileobj=io.BytesIO(bytes_of(["git", "archive", commit]))) as files:
            files.extractall(folder, filter="data")
        yield folder


def program_of(revision):
    """The testloss of the revision, or the one at hand. The former is built once for each commit."""
    if revision is WORKING_TREE:
        bytes_of(["cargo", "build", "--quiet", "--locked"])
        return "target/debug/testloss"
    commit = output(["git", "rev-parse", "--verify", f"{revision}^{{commit}}"]).strip()
    program = OLDER / commit / "testloss"
    if not program.exists():
        with files_of(commit) as folder:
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
    if revision is WORKING_TREE:
        file = pathlib.Path(path)
        return file.read_text(encoding="utf-8") if file.exists() else ""
    is_there = output(["git", "ls-tree", "--name-only", revision, "--", path])
    return output(["git", "show", f"{revision}:{path}"]) if is_there else ""


def ways_from(revision, path):
    """Each way of the change: where it begins, its commits that changed the file at `path`, the oldest first, and
    its end. A pull request is tested as a merge of its branch into the revision. What it adds is then that
    branch, and what was changed in the working tree since the merge."""
    begins, tip, end = revision, "HEAD", WORKING_TREE
    parents = output(["git", "rev-parse", "HEAD^@"]).split()
    if len(parents) == 2 and parents[0] == output(["git", "rev-parse", f"{revision}^{{commit}}"]).strip():
        tip = end = parents[1]
        begins = output(["git", "merge-base", *parents]).strip()
    changed = output(["git", "log", "--first-parent", "--reverse", "--format=%H", f"{begins}..{tip}", "--", path])
    ways = [(begins, changed.split(), end)]
    if end is not WORKING_TREE and output(["git", "status", "--porcelain"]):
        ways.append((output(["git", "rev-parse", "HEAD"]).strip(), [], WORKING_TREE))
    return ways


def stretches(way, has_reasons):
    """The way as pairs of its ends. Before there was a file with reasons nobody was asked for any."""
    begins, changed, end = way
    starts = [begins, *changed]
    while starts and not has_reasons(starts[0]):
        starts.pop(0)
    return list(zip(starts, [*starts[1:], end]))


def judge(start, end, folder):
    """The faults and the new entries of a stretch whose files at the end stand in the folder."""
    programs = [program_of(revision) for revision in (end, start)]
    with ThreadPoolExecutor() as both:
        new, old = both.map(lambda program: look(program, start, folder), programs)
    findings = either(found(*new), findings_of(*old, "older testloss"))
    settings_changed = text_at(start, SETTINGS) != text_at(end, SETTINGS)
    try:
        return judged(findings, text_at(start, REASONS), text_at(end, REASONS), settings_changed)
    except ValueError as fault:
        return [str(fault)], []


def judge_stretch(start, end):
    if end is WORKING_TREE:
        return judge(start, end, ".")
    with files_of(end) as folder:
        return judge(start, end, folder)


def altogether(revision):
    """What is lost since the revision as it looks now, whatever its reasons are called by now."""
    lost = map(described, found(*look(program_of(WORKING_TREE), revision, ".")))
    return [f"  {loss}" for loss in sorted(lost)] or ["  nothing"]


def main(revision):
    ways = ways_from(revision, REASONS)
    all_stretches = [one for way in ways for one in stretches(way, lambda commit: text_at(commit, REASONS) != "")]
    is_red = False
    for start, end in all_stretches:
        faults, added = judge_stretch(start, end)
        is_red = is_red or bool(faults)
        name = "the working tree" if end is WORKING_TREE else end[:7]
        print(f"From {start[:7]} to {name}:")
        print("\n".join(f"  {line}" for line in faults or added or ["no test and no assertion was lost"]))
    # What only the merge itself lost stands in no stretch.
    if all_stretches and all_stretches != [(revision, WORKING_TREE)]:
        print(f"Altogether since {revision[:7]}, for the review:", *altogether(revision), sep="\n")
    if is_red:
        print(f"{REASONS} says how a reason is given. If a loss was not meant, bring the test back.")
    return 1 if is_red else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
