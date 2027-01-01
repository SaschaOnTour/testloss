#!/usr/bin/env python3
"""Sees to it that the documents stay true: every invariant stands at code and at a test, every
contract the table names is there, every function of the domain that is seen outside its module has a
contract or a reason why not, and every decision names what enforces it."""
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


def functions(modules):
    """Each function by its type, or else its module: whether it is seen outside and whether it has a contract."""
    found = {}
    for module, code in modules.items():
        owner, waits = module, False
        for line in code.splitlines():
            block = re.match(r"impl(?:<.*?>)? (?:.* for )?(\w+)", line)
            function = re.match(r"\s*(pub(?:\([\w:]+\))? )?(?:const )?fn (\w+)", line)
            if block:
                owner = block[1]
            elif line == "}":
                owner = module
            elif re.match(r"\s*#\[(?:test_)?(?:requires|ensures)\(", line):
                waits = True
            elif function:
                found[f"{owner}::{function[2]}"] = (bool(function[1]), waits)
                waits = False
    return found


def contract_faults(table, modules):
    """Each function of the contracts table needs a contract above it, and the other way round."""
    names = re.findall(r"^\| `(\w+::\w+)` \|.*\|.*\|.*\|$", table, re.MULTILINE)
    held = {name for name, (_, has_contract) in functions(modules).items() if has_contract}
    return ([] if names else ["the table of contracts is empty"]) + [
        *(f"{name} has no contract" for name in names if name not in held),
        *(f"the contract of {name} is not in the table" for name in sorted(held - set(names))),
    ]


def reason_faults(table, modules):
    """Each function seen outside its module has a contract, or a reason in the table of two columns."""
    reasons = set(re.findall(r"^\| `(\w+::\w+)` \| [^|\s][^|]*\|$", table, re.MULTILINE))
    seen = {name: has_contract for name, (is_seen, has_contract) in functions(modules).items() if is_seen}
    return [
        *(f"{name} has neither a contract nor a reason why not" for name, has in sorted(seen.items())
          if not has and name not in reasons),
        *(f"{name} has a reason and is no function seen outside its module" for name in sorted(reasons - set(seen))),
        *(f"{name} has a contract and a reason why not" for name in sorted(reasons) if seen.get(name)),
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


def modules(root, folder):
    """The text of each module that is no test and no proof. Two of one name, such as `mod`, are taken together."""
    found = {}
    for file in sorted((root / folder).rglob("*.rs")):
        if "tests" not in file.relative_to(root).parts and file.name != "proofs.rs":
            found[file.stem] = found.get(file.stem, "") + file.read_text(encoding="utf-8")
    return found


def main():
    root = pathlib.Path(__file__).resolve().parent.parent
    table = (root / "docs/invariants.md").read_text(encoding="utf-8")
    code = texts(root, "src", "*.rs", False)
    tests = texts(root, "src", "*.rs", True) + texts(root, "tests", "*.rs", True)
    faults = invariant_faults(table, code, tests) + contract_faults(table, modules(root, "src"))
    faults += reason_faults(table, modules(root, "src/domain"))
    for file in sorted((root / "docs/adr").glob("*.md")):
        faults += decision_faults(file.name, file.read_text(encoding="utf-8"), root)
    print("\n".join(faults) or "the documents hold")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
