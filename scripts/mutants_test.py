import os
import tempfile
import unittest

import mutants


def row(verdict, killing_test="a test"):
    return {"verdict": verdict, "killing_test": killing_test, "file": "a.rs", "line": 1, "column": 2,
            "operator": "==", "replacement": "!="}


class Judged(unittest.TestCase):
    def test_all_caught_is_green(self):
        self.assertEqual(mutants.judged(0, [row("caught"), row("timeout"), row("unviable")], 0), (0, ["3 mutants: 1 caught, 1 over their time, 1 that do not compile"]))

    def test_a_missed_mutant_is_red_and_named(self):
        self.assertEqual(mutants.judged(2, [row("caught"), row("missed")], 0), (1, ["missed: a.rs:1:2: == -> !="]))

    def test_an_unknown_verdict_is_red(self):
        self.assertEqual(mutants.judged(0, [row("odd")], 0)[0], 1)

    def test_a_catch_no_test_made_is_none(self):
        self.assertEqual(mutants.judged(0, [row("caught", None)], 0), (0, ["1 mutants: 0 caught, 0 over their time, 1 that do not compile"]))

    def test_a_run_that_ended_early_is_red(self):
        self.assertEqual(mutants.judged(4, [], 0)[0], 1)
        self.assertEqual(mutants.judged(4, [row("caught")], 0)[0], 1)
        self.assertEqual(mutants.judged(0, [], 0)[0], 1)

    def test_a_process_ended_for_lack_of_memory_is_red(self):
        self.assertEqual(mutants.judged(0, [row("caught")], 2)[0], 1)


class ByContractsAlone(unittest.TestCase):
    def test_enough_noticed_is_green(self):
        rows = [row("caught"), row("caught"), row("missed"), row("unviable")]
        self.assertEqual(mutants.noticed(2, rows, 0, 66.6), (0, ["the contracts alone notice 2 of 3 faults, 66.6 %"]))

    def test_fewer_noticed_is_red_and_names_the_others(self):
        rows = [row("caught"), row("missed"), row("no_coverage")]
        status, words = mutants.noticed(2, rows, 0, 33.4)
        self.assertEqual(status, 1)
        self.assertEqual(words, ["the contracts alone notice 1 of 3 faults, 33.3 %, and 33.4 % is asked for", "not noticed:",
                                 "missed: a.rs:1:2: == -> !=", "no_coverage: a.rs:1:2: == -> !="])

    def test_a_catch_no_contract_made_does_not_count(self):
        self.assertEqual(mutants.noticed(2, [row("timeout"), row("caught")], 0, 51)[0], 1)
        self.assertEqual(mutants.noticed(2, [row("caught", None), row("caught")], 0, 100)[0], 0)
        self.assertEqual(mutants.noticed(2, [row("odd"), row("caught")], 0, 51)[0], 1)

    def test_a_run_without_a_result_is_red(self):
        self.assertEqual(mutants.noticed(2, [], 0, 0)[0], 1)
        self.assertEqual(mutants.noticed(2, [row("unviable")], 0, 0)[0], 1)
        self.assertEqual(mutants.noticed(2, [row("caught")], 1, 0)[0], 1)
        self.assertEqual(mutants.noticed(4, [row("caught")], 0, 0)[0], 1)


class KilledByTheKernel(unittest.TestCase):
    def counter(self, group, *counted):
        """The file that counts for this group, if these groups have one."""
        with tempfile.TemporaryDirectory() as root:
            os.makedirs(f"{root}/a/b")
            for one in counted:
                with open(f"{root}{one}/memory.events", "w", encoding="utf-8") as f:
                    f.write("oom 0\noom_kill 3\n")
            return mutants.counter_of(group, root).removeprefix(root)

    def test_only_the_own_processes_count_and_not_those_of_the_neighbours(self):
        self.assertEqual(self.counter("0::/a/b\n", "/a/b", "/a"), "/a/b/memory.events")

    def test_a_group_without_a_counter_is_counted_by_the_one_around_it(self):
        self.assertEqual(self.counter("0::/a/b\n", "/a"), "/a/memory.events")
        self.assertEqual(self.counter("0::/\n", ""), "/memory.events")

    def test_without_a_counter_of_the_group_the_whole_machine_counts(self):
        for group in ("0::/a/b\n", "0::/\n", "0::/../x\n", "4:memory:/a\n", ""):
            self.assertEqual(self.counter(group), "/proc/vmstat", group)
        self.assertEqual(self.counter("0::/../a\n", "/a"), "/proc/vmstat")

    def test_this_machine_has_a_counter(self):
        self.assertGreaterEqual(mutants.killed_by_the_kernel(), 0)


class Parts(unittest.TestCase):
    def test_without_a_part_all_tests_judge_and_then_the_contracts_alone(self):
        (every, by_tests), (domain, by_contracts) = mutants.stages(None)
        self.assertEqual((every, by_tests), (["--test-workspace"], mutants.judged))
        self.assertEqual(domain, mutants.of_the_domain())
        self.assertEqual(by_contracts(2, [row("survived")], 0)[0], 1)

    def test_the_parts_together_are_the_whole(self):
        shards = [mutants.stages(f"{one}/2") for one in (1, 2)]
        self.assertEqual([arguments for [(arguments, _)] in shards],
                         [["--test-workspace", "--shard", "1/2"], ["--test-workspace", "--shard", "2/2"]])
        self.assertEqual([arguments for arguments, _ in mutants.stages("contracts")], [mutants.of_the_domain()])


class Environment(unittest.TestCase):
    def test_no_mutant_is_caught_by_chance(self):
        self.assertEqual(mutants.environment()["PROPTEST_CASES"], "0")


if __name__ == "__main__":
    unittest.main()
