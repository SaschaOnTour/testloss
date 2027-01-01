import os
import pathlib
import subprocess
import tempfile
import unittest
from unittest import mock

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

    def test_a_reason_holds_for_the_conditions_it_names(self):
        reason = "- weaker_contract gone: ensures(a || b) new: ensures(c) | a | a.rs | the rule is gone\n"
        weaker = finding("weaker_contract", count=None)
        weaker["contract"] = {"gone": ["ensures(a || b)"], "new": ["ensures(c)"]}
        self.assertEqual(self.faults([weaker], "", reason), [])
        weaker["contract"]["gone"].append("ensures(d)")
        self.assertEqual(len(self.faults([weaker], "", reason)), 2)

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


class TheVersionAtHand(unittest.TestCase):
    def test_without_its_findings_nothing_is_green(self):
        self.assertEqual(lost_tests.found(1, '{"findings": [1]}'), [1])
        for look_at in (lambda: lost_tests.found(2, ""), lambda: lost_tests.altogether("a")):
            with mock.patch.object(lost_tests, "look", return_value=(2, "")), \
                    mock.patch.object(lost_tests, "program_of"), \
                    self.assertRaisesRegex(SystemExit, "ended with 2"):
                look_at()


class Stretches(unittest.TestCase):
    def stretches(self, revision, changed, without=(), end=lost_tests.WORKING_TREE):
        return lost_tests.stretches((revision, changed, end), lambda commit: commit not in without)

    def test_each_reason_is_judged_where_it_was_added(self):
        now = lost_tests.WORKING_TREE
        self.assertEqual(self.stretches("a", []), [("a", now)])
        self.assertEqual(self.stretches("a", ["b", "c"]), [("a", "b"), ("b", "c"), ("c", now)])
        self.assertEqual(self.stretches("a", ["b"], end="c"), [("a", "b"), ("b", "c")])

    def test_before_there_were_reasons_nobody_is_asked_for_one(self):
        now = lost_tests.WORKING_TREE
        self.assertEqual(self.stretches("a", ["b", "c"], "a"), [("b", "c"), ("c", now)])
        self.assertEqual(self.stretches("a", [], "a"), [])


class InARepository(unittest.TestCase):
    """What git has to do with it, in a small repository of its own."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(folder.name)
        self.git("init", "--quiet")

    def git(self, *arguments):
        who = ["-c", "user.name=a", "-c", "user.email=a@example.org"]
        return subprocess.run(["git", *who, *arguments], check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, files):
        for name, text in files.items():
            pathlib.Path(name).write_text(text, encoding="utf-8")
        self.git("add", "--all", "--force")
        self.git("commit", "--quiet", "--message", "x")
        return self.git("rev-parse", "HEAD")

    def test_what_a_pull_request_adds_is_the_line_of_its_branch(self):
        first = self.commit({"a": "1"})
        reasons = [self.commit({"a": text}) for text in ("2", "3")]
        tip = self.commit({"b": "1"})
        now = lost_tests.WORKING_TREE
        self.assertEqual(lost_tests.ways_from(first, "a"), [(first, reasons, now)])

        def joined(*parents):
            return self.git("commit-tree", f"{tip}^{{tree}}", *(f"-p{parent}" for parent in parents), "-m", "x")

        # It is merged into what it began at, or into something newer.
        newer = joined(first)
        for base in (first, newer):
            self.git("update-ref", "HEAD", joined(base, tip))
            self.assertEqual(lost_tests.ways_from(base, "a"), [(first, reasons, tip)])
        # What was changed since is judged by itself.
        pathlib.Path("c").write_text("1", encoding="utf-8")
        merge = self.git("rev-parse", "HEAD")
        self.assertEqual(lost_tests.ways_from(newer, "a"), [(first, reasons, tip), (merge, [], now)])
        # A branch that took in the newer one itself is no such merge.
        self.git("update-ref", "HEAD", joined(tip, newer))
        self.assertEqual(lost_tests.ways_from(first, "a"), [(first, reasons, now)])

    def test_the_files_of_a_commit_stand_in_a_folder_with_all_revisions(self):
        first = self.commit({"a": "1", "ignored": "1", ".gitignore": "ignored"})
        second = self.commit({"a": "2"})
        with lost_tests.files_of(first) as folder:
            self.assertEqual(pathlib.Path(folder, "a").read_text(encoding="utf-8"), "1")
            self.assertEqual(self.git("-C", folder, "show", f"{second}:a"), "2")
            self.assertIn("ignored", self.git("-C", folder, "ls-files").split())
        self.assertFalse(pathlib.Path(folder).exists())

    def test_a_file_is_read_as_it_was_and_as_it_is(self):
        first = self.commit({"a": "1"})
        pathlib.Path("a").write_text("2", encoding="utf-8")
        texts = [lost_tests.text_at(revision, "a") for revision in (first, lost_tests.WORKING_TREE)]
        self.assertEqual(texts, ["1", "2"])
        self.assertEqual(lost_tests.text_at(first, "b") + lost_tests.text_at(lost_tests.WORKING_TREE, "b"), "")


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
