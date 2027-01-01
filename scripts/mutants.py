#!/usr/bin/env python3
"""Judges every mutant with turtles, and makes up for what turtles 0.5.3 gets wrong.

- It calls a mutant caught when the kernel ended the test for lack of memory.
- It calls a mutant caught that no test noticed, since a constant no longer evaluates.
- It remembers verdicts under a key that leaves out files a test reads, so none is kept.

Then it judges those of the domain once more by the contracts alone, on every small input. A mutant
that only a test notices is one that the program would not notice in use.

  scripts/mutants.py             both
  scripts/mutants.py 1/2         the first half of the mutants, by all tests
  scripts/mutants.py contracts   those of the domain, by the contracts alone
"""
import glob
import json
import os
import shutil
import subprocess
import sys
from collections import Counter

OUTCOMES = "target/turtles/outcomes.jsonl"
REMEMBERED = ".turtles"
GOOD = ("caught", "timeout")
# How many of a hundred mutants of the domain the contracts alone have to notice, without those that only ran
# over their time. It only ever rises:
# to lower it is to make the contracts weaker, and needs the owner's word.
BY_CONTRACTS = 74.1
ENDS_WITH_A_RESULT = (0, 2)
ARGUMENTS = [
    "turtles", "run", "--config", ".cargo/turtles.toml", "--timeout-as-caught",
    "--timeout-multiplier", "5", "--min-timeout-ms", "20000", "--max-prune-iterations", "128", "--format", "human",
]


def verdict(row):
    """The row's verdict; one that is caught without a test that noticed does not compile."""
    return "unviable" if row["verdict"] == "caught" and not row.get("killing_test") else row["verdict"]


def place(row):
    return f"{row['file']}:{row['line']}:{row['column']}: {row['operator']} -> {row['replacement']}"


def judged(status, rows, killed):
    """The exit status of this script and what it has to say. Whatever is not known as good is red."""
    if killed:
        return 1, [f"the kernel ended {killed} processes for lack of memory, which turtles takes for a catch"]
    left = [f"{verdict(row)}: {place(row)}" for row in rows if verdict(row) not in (*GOOD, "unviable")]
    if left:
        return 1, left
    if status != 0 or not rows:
        return 1, [f"turtles ended with {status} and {len(rows)} mutants"]
    count = Counter(map(verdict, rows))
    return 0, [f"{len(rows)} mutants: {count['caught']} caught, {count['timeout']} over their time, "
               f"{count['unviable']} that do not compile"]


def counter_of(group, root="/sys/fs/cgroup"):
    """The file that counts the processes the kernel killed in this group, as /proc/self/cgroup names it, and in
    those within it. Without one it is the file for the whole machine, where those of others count too."""
    path = next((line[3:] for line in group.splitlines() if line.startswith("0::/")), None)
    if path is None or ".." in path.split("/"):
        return "/proc/vmstat"
    parts = [part for part in path.split("/") if part]
    around = ["/".join([root, *parts[:depth], "memory.events"]) for depth in range(len(parts), -1, -1)]
    return next(filter(os.path.exists, around), "/proc/vmstat")


def killed_by_the_kernel():
    with open("/proc/self/cgroup", encoding="utf-8") as f:
        counter = counter_of(f.read())
    with open(counter, encoding="utf-8") as f:
        return next(int(line.split()[1]) for line in f if line.startswith("oom_kill "))


def environment():
    host = next(line.split(": ")[1] for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
                if line.startswith("host: "))
    runner = f"CARGO_TARGET_{host.upper().replace('-', '_')}_RUNNER"
    # turtles builds each mutant in, and some of them only warn.
    kept = {k: v for k, v in os.environ.items() if k != "RUSTFLAGS" and not k.startswith(("GIT_", "NEXTEST"))}
    # A mutant that only a random test catches would survive the next run, so those tests get no case.
    # All mutants are in one build, so what a little optimising costs is soon won back: the tests over
    # every small input take a sixth of the time. The checks of overflow stay on.
    return {**kept, "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_TEST_DEBUG": "0", "PROPTEST_CASES": "0", "INSTA_UPDATE": "no",
            "CARGO_PROFILE_DEV_OPT_LEVEL": "1", "CARGO_PROFILE_TEST_OPT_LEVEL": "1",
            runner: f"bash {os.path.abspath('scripts/limited-test.sh')}"}


def noticed(status, rows, killed, wanted):
    """The exit status of this script for a run in which nothing but the contracts can notice a mutant."""
    built = [row for row in rows if verdict(row) != "unviable"]
    if killed or status not in ENDS_WITH_A_RESULT or not built:
        return 1, [f"turtles ended with {status}, {len(built)} mutants and {killed} processes killed for lack of memory"]
    # One that runs over its time was noticed by no contract, and how long it takes is another each time.
    left = [row for row in built if verdict(row) != "caught"]
    # Cut off and not rounded, so that it never says more than was noticed.
    share = 1000 * (len(built) - len(left)) // len(built) / 10
    said = f"the contracts alone notice {len(built) - len(left)} of {len(built)} faults, {share} %"
    if share < wanted:
        return 1, [f"{said}, and {wanted} % is asked for", "not noticed:", *(f"{verdict(row)}: {place(row)}" for row in left)]
    return 0, [said]


def of_the_domain():
    """What turtles is to be told so that it judges the domain by the tests that only call it."""
    files = [file for file in sorted(glob.glob("src/domain/*.rs")) if not file.endswith("proofs.rs")]
    return ["--lib", "--test", "domain::tests::small_inputs::", *(word for file in files for word in ("--file", file))]


def run(arguments):
    """Lets turtles judge: its exit status, the rows, the processes killed meanwhile and what it printed."""
    shutil.rmtree(REMEMBERED, ignore_errors=True)
    if os.path.exists(OUTCOMES):
        os.remove(OUTCOMES)
    before = killed_by_the_kernel()
    jobs = str(max(1, (os.cpu_count() or 1) // 2))
    done = subprocess.run([*ARGUMENTS, *arguments, "-j", jobs], env=environment(), stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, check=False)
    rows = []
    if os.path.exists(OUTCOMES):
        with open(OUTCOMES, encoding="utf-8") as f:
            rows = [json.loads(line) for line in f if line.strip()]
    return done.returncode, rows, killed_by_the_kernel() - before, done.stdout


def stages(part):
    """What turtles is told and who judges the result: for one part, or for all without one."""
    by_tests = (["--test-workspace"], judged)
    by_contracts = (of_the_domain(), lambda *result: noticed(*result, BY_CONTRACTS))
    if part is None:
        return [by_tests, by_contracts]
    return [by_contracts] if part == "contracts" else [([*by_tests[0], "--shard", part], judged)]


def main():
    # turtles builds without the network, and where a part runs alone nobody has loaded anything yet.
    subprocess.run(["cargo", "fetch", "--locked"], check=True)
    red = 0
    for arguments, judge in stages(*sys.argv[1:] or [None]):
        *result, printed = run(arguments)
        status, words = judge(*result)
        print("\n".join(words))
        if status and not result[1]:
            print(printed[-3000:])
        red = red or status
    return red


if __name__ == "__main__":
    sys.exit(main())
