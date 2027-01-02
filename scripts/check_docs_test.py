import pathlib
import tempfile
import unittest

import check_docs

TABLE = "| INV-1 | Rule | x |\n| INV-2 | Rule | x |\n| `a::pair` | | all | INV-1 |\n"
CODE = "/// Text (INV-1, INV-2).\n#[ensures(ret\n > 0)]\n#[inline]\npub(crate) fn pair() {}\n"
METHODS = "impl<'a> From<&'a str> for Set<'a> {\n    fn from() {}\n}\nimpl Set<'_> {\n    #[ensures(ret)]\n    pub(crate) fn of() {}\n    pub(super) const fn len() {}\n    fn own() {}\n}\nfn last() {}\n"


class Invariants(unittest.TestCase):
    def test_a_range_at_a_test_names_all_between(self):
        self.assertEqual(check_docs.invariant_faults(TABLE, CODE, "//! INV-1 to INV-2"), [])

    def test_what_is_missing_or_unknown_is_named(self):
        self.assertEqual(check_docs.invariant_faults(TABLE, "INV-1", "INV-2 INV-3"),
                         ["INV-2 stands at no code", "INV-1 stands at no test", "INV-3 is not in the table"])

    def test_an_empty_table_is_a_fault(self):
        self.assertEqual(check_docs.invariant_faults("", "", ""), ["the table of invariants is empty"])


class Contracts(unittest.TestCase):
    def test_table_and_code_agree(self):
        self.assertEqual(check_docs.contract_faults(TABLE, {"a": CODE}), [])

    def test_one_that_only_tests_check_is_a_contract_too(self):
        self.assertEqual(check_docs.contract_faults(TABLE, {"a": CODE.replace("#[ensures", "#[test_ensures")}), [])

    def test_a_function_goes_by_its_type_or_else_by_its_module(self):
        found = check_docs.functions({"set": METHODS})
        self.assertEqual(found, {"Set::from": (False, False), "Set::of": (True, True), "Set::len": (True, False),
                                 "Set::own": (False, False), "set::last": (False, False)})

    def test_a_function_seen_outside_its_module_has_a_contract_or_a_reason(self):
        table = "| `Set::of` | | x | INV-1 |\n"
        lacks = ["Set::len has neither a contract nor a reason why not"]
        self.assertEqual(check_docs.reason_faults(table, {"set": METHODS}), lacks)
        self.assertEqual(check_docs.reason_faults(table + "| `Set::len` | |\n", {"set": METHODS}), lacks)
        self.assertEqual(check_docs.reason_faults(table + "| `Set::len` | It adds up. |\n", {"set": METHODS}), [])

    def test_a_reason_that_is_no_longer_needed_is_a_fault(self):
        table = "| `Set::len` | It adds up. |\n"
        self.assertEqual(check_docs.reason_faults(table + "| `Set::of` | x |\n| `Set::gone` | x |\n", {"set": METHODS}),
                         ["Set::gone has a reason and is no function seen outside its module", "Set::of has a contract and a reason why not"])

    def test_a_removed_or_an_unlisted_contract_is_a_fault(self):
        self.assertEqual(check_docs.contract_faults(TABLE, {"a": "fn pair() {}"}), ["a::pair has no contract"])
        self.assertEqual(check_docs.contract_faults(TABLE, {"a": CODE + "#[requires(x)]\nfn other() {}"}),
                         ["the contract of a::other is not in the table"])


class Decisions(unittest.TestCase):
    def faults(self, text):
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            (root / "a.toml").write_text("name = \"rule\"\n", encoding="utf-8")
            return check_docs.decision_faults("0001.md", text, root)

    def test_what_is_named_is_there(self):
        self.assertEqual(self.faults("Enforced by: `a.toml` (`rule`), `a.toml`"), [])

    def test_what_is_named_is_not_there(self):
        self.assertEqual(self.faults("Enforced by: `a.toml` (`other`)"), ["0001.md names other in a.toml, which does not stand there"])
        self.assertEqual(self.faults("Enforced by: `b.toml`"), ["0001.md names b.toml, which is not there"])
        self.assertEqual(self.faults("nothing"), ["0001.md does not say what enforces it"])


if __name__ == "__main__":
    unittest.main()
