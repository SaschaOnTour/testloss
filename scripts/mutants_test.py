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


if __name__ == "__main__":
    unittest.main()
