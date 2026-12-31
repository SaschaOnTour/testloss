#!/usr/bin/env python3
"""Judges every mutant with turtles, and makes up for what turtles 0.5.3 gets wrong.

- It calls a mutant caught when the kernel ended the test for lack of memory.
- It calls a mutant caught that no test noticed, since a constant no longer evaluates.
- It remembers verdicts under a key that leaves out files a test reads, so none is kept.
"""
import json
import os
import shutil
import subprocess
import sys

OUTCOMES = "target/turtles/outcomes.jsonl"
REMEMBERED = ".turtles"
GOOD = ("caught", "timeout")
ARGUMENTS = [
    "turtles", "run", "--config", ".cargo/turtles.toml", "--test-workspace", "--timeout-as-caught",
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
    return 0, [f"{len(rows)} mutants, {sum(verdict(row) in GOOD for row in rows)} caught"]


def killed_by_the_kernel():
    with open("/proc/vmstat", encoding="utf-8") as f:
        return next(int(line.split()[1]) for line in f if line.startswith("oom_kill "))


def environment():
    host = next(line.split(": ")[1] for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
                if line.startswith("host: "))
    runner = f"CARGO_TARGET_{host.upper().replace('-', '_')}_RUNNER"
    # turtles builds each mutant in, and some of them only warn.
    kept = {k: v for k, v in os.environ.items() if k != "RUSTFLAGS" and not k.startswith(("GIT_", "NEXTEST"))}
    return {**kept, "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_TEST_DEBUG": "0",
            runner: f"bash {os.path.abspath('scripts/limited-test.sh')}"}


def main():
    shutil.rmtree(REMEMBERED, ignore_errors=True)
    if os.path.exists(OUTCOMES):
        os.remove(OUTCOMES)
    before = killed_by_the_kernel()
    jobs = str(max(1, (os.cpu_count() or 1) // 2))
    done = subprocess.run([*ARGUMENTS, "-j", jobs], env=environment(), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
    rows = []
    if os.path.exists(OUTCOMES):
        with open(OUTCOMES, encoding="utf-8") as f:
            rows = [json.loads(line) for line in f if line.strip()]
    status, words = judged(done.returncode, rows, killed_by_the_kernel() - before)
    print("\n".join(words))
    if status and not rows:
        print(done.stdout[-3000:])
    return status


if __name__ == "__main__":
    sys.exit(main())
