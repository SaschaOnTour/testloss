//! What keeps a Python test or its assertions from running.

use super::{NONE, each, edited, reasons};

pub(super) const TEST: &str = "def test_a():\n    assert f() == 1\n";
const OFF: [&str; 1] = ["test_ignored test_a test_a.py:1 new"];

fn after(new: &str) -> Vec<String> {
    edited("test_a.py", TEST, new)
}

#[test]
fn a_test_whose_name_is_taken_by_a_later_one_does_not_run() {
    let old = format!("{TEST}def test_b():\n    assert g() == 2\n");
    let new = old.replace("test_b", "test_a");
    assert_eq!(
        edited("test_a.py", &old, &new),
        ["test_ignored test_a test_a.py:1 new"]
    );
    assert_eq!(
        reasons(&[("test_a.py", &old)], &[("test_a.py", &new)]),
        ["another of the same name follows and takes its place"]
    );
    let class = |second: &str| {
        format!(
            "class TestA:\n    def test_a(self): assert a\nclass {second}:\n    def test_b(self): assert b\n"
        )
    };
    assert_eq!(
        edited("test_a.py", &class("TestB"), &class("TestA")),
        ["test_ignored test_a test_a.py:2 new"]
    );
    // Only one of these is ever there.
    let choice =
        "if x:\n    def test_a(): assert f() == 1\nelse:\n    def test_a(): assert f() == 1\n";
    assert_eq!(after(choice), NONE);
    let apart = format!("class TestA:\n    def test_a(self): pass\n{TEST}");
    assert_eq!(after(&apart), NONE);
}

#[test]
fn a_class_or_file_can_say_that_it_holds_no_tests() {
    assert_eq!(after(&format!("{TEST}__test__ = False\n")), OFF);
    assert_eq!(after(&format!("{TEST}__test__ = True\n")), NONE);
    assert_eq!(after(&format!("{TEST}x = False\n")), NONE);
}

#[test]
fn a_file_that_skips_itself_does_not_run() {
    for (skip, is_off) in [
        ("pytest.skip('why', allow_module_level=True)", true),
        ("raise unittest.SkipTest('why')", true),
        ("raise SkipTest", true),
        ("pytest.importorskip('x')", true),
        ("x = pytest.importorskip('x')", true),
        (
            "if x:\n    pytest.skip('why', allow_module_level=True)",
            true,
        ),
        ("if x: pass\nelif y: raise SkipTest", true),
        (
            "try: import x\nexcept ImportError: pytest.skip('why')",
            true,
        ),
        ("try: import x\nexcept ImportError: x = None", false),
        ("raise ValueError", false),
        ("print('skip')", false),
        ("skip", false),
        ("x.skip()", false),
    ] {
        let expected: &[&str] = if is_off { &OFF } else { &[] };
        assert_eq!(after(&format!("{TEST}{skip}\n")), expected, "{skip}");
    }
    // From one condition to always is worse.
    let some = format!("{TEST}if x: pytest.skip('why')\n");
    let always = format!("{TEST}pytest.skip('why')\n");
    assert_eq!(edited("test_a.py", &some, &always), OFF);
}

#[test]
fn a_class_that_pytest_does_not_collect_does_not_run() {
    let class = |head: &str| format!("class {head}:\n    def test_a(self): assert f() == 1\n");
    let old = class("TestA");
    let off = ["test_ignored test_a test_a.py:2 new"];
    assert_eq!(edited("test_a.py", &old, &class("HelperA")), off);
    assert_eq!(edited("test_a.py", &old, &class("HelperA()")), off);
    assert_eq!(
        reasons(&[("test_a.py", &old)], &[("test_a.py", &class("A"))]),
        ["pytest does not collect a class A that has no base"]
    );
    assert_eq!(edited("test_a.py", &old, &class("HelperA(TestCase)")), NONE);
    let shared = format!("{}class TestB(HelperA, TestCase): pass\n", class("HelperA"));
    assert_eq!(edited("test_a.py", &old, &shared), NONE);
}

#[test]
fn an_assertion_that_is_not_reached_checks_nothing() {
    let test = |body: &str| format!("def test_a():\n    {body}\n");
    each(
        &[
            "return\n    assert f() == 1",
            "pytest.skip('why')\n    assert f() == 1",
            "self.skipTest('why')\n    assert f() == 1",
            "raise SkipTest\n    assert f() == 1",
            "sys.exit(0)\n    assert f() == 1",
            "exit()\n    assert f() == 1",
            "return\n    def g(): pass\n    assert f() == 1",
            "skip()\n    assert f() == 1",
            "if False:\n        assert f() == 1",
            "if 0:\n        assert f() == 1",
            "while False:\n        assert f() == 1",
            "for x in y:\n        continue\n        assert f() == 1",
            "for x in y:\n        break\n        assert f() == 1",
        ],
        &["fewer_assertions test_a test_a.py:1 new 1->0 assertions"],
        |body| after(&test(body)),
    );
    each(
        &[
            "if x:\n        return\n    assert f() == 1",
            "if x:\n        pytest.skip('why')\n    assert f() == 1",
            "x.skip\n    assert f() == 1",
            "return self.assertEqual(f(), 1)",
            "x.skip()\n    assert f() == 1",
            "x.exit()\n    assert f() == 1",
            "x().exit()\n    assert f() == 1",
            "if False:\n        pass\n    else:\n        assert f() == 1",
            "if 1:\n        assert f() == 1",
            "if x:\n        assert f() == 1",
            "while x:\n        assert f() == 1",
            "while False:\n        pass\n    else:\n        assert f() == 1",
            "x()()\n    assert f() == 1",
            "def g():\n        return\n    assert f() == 1",
        ],
        &NONE,
        |body| after(&test(body)),
    );
}

#[test]
fn an_assertion_about_constants_checks_nothing() {
    let test = |body: &str| format!("def test_a(self):\n    {body}\n");
    each(
        &[
            "assert True",
            "assert 1 == 1",
            "assert 'a' in 'abc', x",
            "self.assertTrue(True)",
            "self.assertFalse(False)",
            "self.assertEqual(1, 1, x)",
            "self.assertIsNone(None)",
        ],
        &["fewer_assertions test_a test_a.py:1 new 1->0 assertions"],
        |body| after(&test(body)),
    );
    let old = test("assert x");
    each(
        &[
            "assert False",
            "assert False, x",
            "self.assertTrue(False)",
            "assert 1 == x",
            "assert_that(1, 1)",
            "self.assertEqual(1, x)",
            "self.assertTrue()",
        ],
        &NONE,
        |body| edited("test_a.py", &old, &test(body)),
    );
}

#[test]
fn an_error_that_is_no_longer_expected_is_a_lost_assertion() {
    let test = |call: &str| format!("def test_a():\n    with {call}:\n        f()\n");
    each(
        &[
            "pytest.raises(E)",
            "raises(E, match='x')",
            "pytest.warns(E)",
            "pytest.deprecated_call()",
        ],
        &["fewer_assertions test_a test_a.py:1 new 1->0 assertions"],
        |call| edited("test_a.py", &test(call), &test("x")),
    );
    assert_eq!(
        edited(
            "test_a.py",
            &test("pytest.raises(E)"),
            "def test_a():\n    assert f()\n"
        ),
        ["weaker_assertions test_a test_a.py:1 new 1->0 comparisons"]
    );
}

#[test]
fn the_report_counts_the_assertions_that_are_idle() {
    for idle in [
        "return\n    assert f() == 1\n    assert f() == 1",
        "if False:\n        assert f() == 1\n    assert True",
        "while False:\n        assert f() == 1\n        self.assertTrue(True)",
    ] {
        let after = format!("def test_a():\n    {idle}\n");
        assert_eq!(
            reasons(&[("test_a.py", TEST)], &[("test_a.py", &after)]),
            ["assertions that are never reached or compare constants are not counted, here 2"],
            "{idle}"
        );
    }
}
