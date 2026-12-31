import unittest

import lost_tests


def finding(kind="test_vanished", name="a", file="a.rs", count=("tests", 1, 0)):
    unit, before, after = count or (None, None, None)
    return {"kind": kind, "name": name, "file": file,
            "count": count and {"unit": unit, "before": before, "after": after}}


TOP = "# Text\n- test_vanished | an | example.rs | why\n\n## Entries\n\n"
REASON = "- test_vanished | a | a.rs | the rule is gone\n"


def judged(findings, old, new, settings_changed=False):
    return lost_tests.judged(findings, TOP + old, TOP + new, settings_changed)


class Judged(unittest.TestCase):
    def faults(self, *arguments):
        return judged(*arguments)[0]

    def test_a_loss_without_a_reason_is_a_fault(self):
        self.assertEqual(self.faults([finding()], "", ""), ["no reason is given for: test_vanished | a | a.rs"])

    def test_a_loss_with_a_new_reason_is_none_and_is_shown_with_it(self):
        faults, shown = judged([finding()], "", REASON)
        self.assertEqual((faults, shown), ([], ["test_vanished | a | a.rs | the rule is gone"]))

    def test_an_old_reason_covers_no_new_loss(self):
        self.assertEqual(self.faults([], REASON, REASON), [])
        self.assertEqual(len(self.faults([finding()], REASON, REASON)), 1)
        self.assertEqual(self.faults([finding()], REASON, REASON + REASON), [])

    def test_each_of_two_equal_losses_needs_a_reason(self):
        self.assertEqual(len(self.faults([finding(), finding()], "", REASON)), 1)
        self.assertEqual(self.faults([finding(), finding()], "", REASON + REASON), [])

    def test_a_reason_without_its_loss_is_a_fault(self):
        for found in ([], [finding(name="b")], [finding(file="b.rs")], [finding(kind="test_ignored", count=None)]):
            self.assertIn("nothing was lost that fits: test_vanished | a | a.rs", self.faults(found, "", REASON))

    def test_a_reason_holds_for_the_counts_it_names(self):
        reason = "- fewer_assertions 5->3 | a | a.rs | two said the same\n"
        fewer = [finding("fewer_assertions", count=("assertions", 5, after)) for after in (3, 2)]
        self.assertEqual(self.faults(fewer[:1], "", reason), [])
        self.assertEqual(len(self.faults(fewer[1:], "", reason)), 2)

    def test_an_old_reason_cannot_be_removed_or_rewritten(self):
        for new in ("", REASON.replace("gone", "back")):
            self.assertIn("an old entry is gone: test_vanished | a | a.rs | the rule is gone",
                          self.faults([], REASON, new))

    def test_changed_settings_need_a_reason_as_they_can_hide_a_loss(self):
        reason = "- settings_changed | testloss.toml | the examples are no tests\n"
        self.assertEqual(self.faults([], "", "", True), ["no reason is given for: settings_changed | testloss.toml"])
        self.assertEqual(self.faults([], "", reason, True), [])
        self.assertEqual(len(self.faults([], "", reason, False)), 1)


class BothVersions(unittest.TestCase):
    def test_a_loss_both_name_is_one(self):
        self.assertEqual(lost_tests.either([finding()], [finding()]), [finding()])

    def test_what_only_one_of_them_names_counts(self):
        new, old = finding(name="new"), finding(name="old")
        self.assertEqual(lost_tests.either([new], [old]), [new, old])
        self.assertEqual(lost_tests.either([], [old]), [old])

    def test_two_equal_losses_stay_two(self):
        self.assertEqual(len(lost_tests.either([finding()], [finding(), finding()])), 2)
        self.assertEqual(len(lost_tests.either([finding(), finding()], [finding()])), 2)

    def test_a_field_only_one_version_knows_makes_no_second_loss(self):
        self.assertEqual(len(lost_tests.either([{**finding(), "because": "x"}], [finding()])), 1)

    def test_an_older_version_that_fails_needs_a_reason(self):
        failed = lost_tests.findings_of(2, "", "older testloss")
        self.assertEqual(judged(failed, "", "")[0], ["no reason is given for: run_failed | older testloss"])
        self.assertEqual(judged(failed, "", "- run_failed | older testloss | it cannot read edition 2027\n")[0], [])

    def test_a_report_gives_its_findings(self):
        self.assertEqual(lost_tests.findings_of(1, '{"findings": [1]}', "x"), [1])
        self.assertEqual(lost_tests.findings_of(0, '{"findings": []}', "x"), [])


class Entries(unittest.TestCase):
    def test_a_name_can_hold_the_sign_between_the_parts(self):
        entry = "- test_vanished | run 'a | b' | a.sh | gone\n"
        self.assertEqual(judged([finding(name="run 'a |\n b'", file="a.sh")], "", entry)[0], [])

    def test_a_file_as_a_whole_has_no_name(self):
        entry = "- snapshot_deleted | a.snap | gone\n"
        found = finding("snapshot_deleted", None, "a.snap", None)
        self.assertEqual(judged([found], "", entry)[0], [])

    def test_an_entry_without_a_reason_is_a_fault(self):
        for entry in ("- test_vanished", "- test_vanished | a.rs", "- test_vanished | a | a.rs | ", "- x | | y"):
            with self.assertRaisesRegex(ValueError, "no entry"):
                judged([], "", entry)


if __name__ == "__main__":
    unittest.main()
