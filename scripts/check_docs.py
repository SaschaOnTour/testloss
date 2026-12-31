#!/usr/bin/env python3
"""Sees to it that the documents stay true: every invariant stands at code and at a test, every
contract the table names is there, and every decision names what enforces it."""
import pathlib
import re
import sys

INVARIANT = re.compile(r"\bINV-\d+\b")
ENFORCED = re.compile(r"^Enforced by: (.+)$", re.MULTILINE)


def invariant_faults(table, code, tests):
    """`code` and `tests` are the texts of all files of the kind."""
    known = set(re.findall(r"^\| (INV-\d+) \|", table, re.MULTILINE))
    in_code, in_tests = set(INVARIANT.findall(code)), set(INVARIANT.findall(tests))
    # "INV-1 to INV-5" names those between as well.
    for first, last in re.findall(r"INV-(\d+) to INV-(\d+)", tests):
        in_tests |= {f"INV-{n}" for n in range(int(first), int(last) + 1)}
    return ([] if known else ["the table of invariants is empty"]) + [
        *(f"{name} stands at no code" for name in sorted(known - in_code)),
        *(f"{name} stands at no test" for name in sorted(known - in_tests)),
        *(f"{name} is not in the table" for name in sorted((in_code | in_tests) - known)),
    ]


def contracted(code):
    """The names of the functions with a contract above them."""
    names, waits = set(), False
    for line in code.splitlines():
        function = re.match(r"\s*(?:pub(?:\([\w:]+\))? )?fn (\w+)", line)
        if re.match(r"\s*#\[(?:requires|ensures)\(", line):
            waits = True
        elif function:
            names |= {function[1]} if waits else set()
            waits = False
    return names


def contract_faults(table, code):
    """Each function of the contracts table needs a contract above it, and the other way round."""
    names = re.findall(r"^\| `(?:\w+::)*(\w+)` \|", table, re.MULTILINE)
    held = contracted(code)
    return ([] if names else ["the table of contracts is empty"]) + [
        *(f"{name} has no contract" for name in names if name not in held),
        *(f"the contract of {name} is not in the table" for name in sorted(held - set(names))),
    ]


def decision_faults(name, text, root):
    enforced = ENFORCED.findall(text)
    if not enforced:
        return [f"{name} does not say what enforces it"]
    faults = []
    for file, wanted in re.findall(r"`([^`]+)`(?: \(`([^`]+)`\))?", enforced[0]):
        path = root / file
        if not path.exists():
            faults.append(f"{name} names {file}, which is not there")
        elif wanted and wanted not in path.read_text(encoding="utf-8"):
            faults.append(f"{name} names {wanted} in {file}, which does not stand there")
    return faults


def texts(root, folder, pattern, in_tests):
    files = sorted((root / folder).rglob(pattern))
    return "\n".join(f.read_text(encoding="utf-8") for f in files if ("tests" in f.relative_to(root).parts) == in_tests)


def main():
    root = pathlib.Path(__file__).resolve().parent.parent
    table = (root / "docs/invariants.md").read_text(encoding="utf-8")
    code = texts(root, "src", "*.rs", False)
    tests = texts(root, "src", "*.rs", True) + texts(root, "tests", "*.rs", True)
    faults = invariant_faults(table, code, tests) + contract_faults(table, code)
    for file in sorted((root / "docs/adr").glob("*.md")):
        faults += decision_faults(file.name, file.read_text(encoding="utf-8"), root)
    print("\n".join(faults) or "the documents hold")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
