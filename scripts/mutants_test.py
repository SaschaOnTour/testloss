import unittest

import mutants


def row(verdict, killing_test="a test"):
    return {"verdict": verdict, "killing_test": killing_test, "file": "a.rs", "line": 1, "column": 2,
            "operator": "==", "replacement": "!="}


class Judged(unittest.TestCase):
    def test_all_caught_is_green(self):
        self.assertEqual(mutants.judged(0, [row("caught"), row("timeout"), row("unviable")], 0), (0, ["3 mutants, 2 caught"]))

    def test_a_missed_mutant_is_red_and_named(self):
        self.assertEqual(mutants.judged(2, [row("caught"), row("missed")], 0), (1, ["missed: a.rs:1:2: == -> !="]))

    def test_an_unknown_verdict_is_red(self):
        self.assertEqual(mutants.judged(0, [row("odd")], 0)[0], 1)

    def test_a_catch_no_test_made_is_none(self):
        self.assertEqual(mutants.judged(0, [row("caught", None)], 0), (0, ["1 mutants, 0 caught"]))

    def test_a_run_that_ended_early_is_red(self):
        self.assertEqual(mutants.judged(4, [], 0)[0], 1)
        self.assertEqual(mutants.judged(4, [row("caught")], 0)[0], 1)
        self.assertEqual(mutants.judged(0, [], 0)[0], 1)

    def test_a_process_ended_for_lack_of_memory_is_red(self):
        self.assertEqual(mutants.judged(0, [row("caught")], 2)[0], 1)


class ByContractsAlone(unittest.TestCase):
    def test_enough_noticed_is_green(self):
        rows = [row("caught"), row("timeout"), row("missed"), row("unviable")]
        self.assertEqual(mutants.noticed(2, rows, 0, 66.6), (0, ["the contracts alone notice 2 of 3 faults, 66.6 %"]))

    def test_fewer_noticed_is_red_and_names_the_others(self):
        rows = [row("caught"), row("missed"), row("no_coverage")]
        status, words = mutants.noticed(2, rows, 0, 33.4)
        self.assertEqual(status, 1)
        self.assertEqual(words, ["the contracts alone notice 1 of 3 faults, 33.3 %, and 33.4 % is asked for", "not noticed:",
                                 "missed: a.rs:1:2: == -> !=", "no_coverage: a.rs:1:2: == -> !="])

    def test_a_catch_no_contract_made_does_not_count(self):
        self.assertEqual(mutants.noticed(2, [row("caught", None), row("caught")], 0, 100)[0], 0)
        self.assertEqual(mutants.noticed(2, [row("odd"), row("caught")], 0, 51)[0], 1)

    def test_a_run_without_a_result_is_red(self):
        self.assertEqual(mutants.noticed(2, [], 0, 0)[0], 1)
        self.assertEqual(mutants.noticed(2, [row("unviable")], 0, 0)[0], 1)
        self.assertEqual(mutants.noticed(2, [row("caught")], 1, 0)[0], 1)
        self.assertEqual(mutants.noticed(4, [row("caught")], 0, 0)[0], 1)


class Environment(unittest.TestCase):
    def test_no_mutant_is_caught_by_chance(self):
        self.assertEqual(mutants.environment()["PROPTEST_CASES"], "0")


if __name__ == "__main__":
    unittest.main()
