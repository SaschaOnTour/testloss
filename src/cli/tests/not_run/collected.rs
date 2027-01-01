//! Which Python tests `pytest` never collects, and marks it knows under another name.

use super::python::TEST;
use super::{NONE, each, edited, reasons};

const OFF: [&str; 1] = ["test_ignored test_a test_a.py:1 new"];

fn after(new: &str) -> Vec<String> {
    edited("test_a.py", TEST, new)
}

/// The kinds of the findings if these lines come to stand above the test.
fn below(lines: &str) -> Vec<String> {
    let findings = after(&format!("{lines}\n{TEST}"));
    let kinds = findings.iter().filter_map(|f| f.split(' ').next());
    kinds.map(str::to_owned).collect()
}

/// The test, set in below `head`.
fn under(head: &str) -> String {
    format!("{head}\n    def test_a():\n        assert f() == 1\n")
}

#[test]
fn a_test_that_is_never_defined_for_the_file_does_not_run() {
    let off = ["test_ignored test_a test_a.py:2 new"];
    each(
        &["def outer():", "if False:", "if not True:", "while 0:"],
        &off,
        |head| after(&under(head)),
    );
    let otherwise = format!("if True:\n    pass\n{}", under("else:"));
    assert_eq!(after(&otherwise), ["test_ignored test_a test_a.py:4 new"]);
    let because = |head: &str| reasons(&[("test_a.py", TEST)], &[("test_a.py", &under(head))]);
    assert_eq!(
        because("def outer():"),
        ["it stands in a function, where no test run looks"]
    );
    assert_eq!(
        because("if False:"),
        ["it stands in a branch that is never taken"]
    );
    each(&["if x:", "if True:", "if 'x':"], &NONE, |head| {
        after(&under(head))
    });
    // The same holds for a class in such a place.
    let class = "    class TestA:\n        def test_a(self): assert f() == 1\n";
    let hidden = format!("def outer():\n{class}");
    assert_eq!(after(&hidden), ["test_ignored test_a test_a.py:3 new"]);
}

#[test]
fn a_mark_is_known_by_the_name_it_was_imported_under() {
    each(
        &[
            "from unittest import skip as disabled\n@disabled('x')",
            "import unittest as u\n@u.skip('x')",
            "from pytest import mark as m\n@m.skip",
            "from pytest import *\n@mark.skip",
            "try: from unittest import skip as disabled\nexcept E: pass\n@disabled('x')",
            "import pytest as p\np.skip('x', allow_module_level=True)",
            "disabled = pytest.mark.skip(reason='x')\n@disabled",
            "disabled = pytest.mark.skip\n@disabled(reason='x')",
            "disabled = mark.skipif\n@disabled(x, reason='x')",
            "disabled = pytest.mark.skipif(x, reason='x')\n@disabled",
            "disabled = pytest.mark.skip\npytestmark = [disabled]",
        ],
        &["test_ignored"],
        below,
    );
    each(
        &[
            "from tools import skip as disabled\n@disabled('x')",
            "disabled = 1\n@disabled",
            "from unittest import skip as disabled\n@other",
        ],
        &NONE,
        below,
    );
}

#[test]
fn a_condition_made_of_constants_is_known() {
    each(
        &[
            "@skipIf(True, 'x')",
            "@skipUnless(0, 'x')",
            "@pytest.mark.skipif(1, reason='x')",
            "@pytest.mark.skipif(condition=not False, reason='x')",
            "@pytest.mark.xfail(True, reason='x')",
            "@pytest.mark.xfail(reason='x')",
            // It says so as code.
            "@pytest.mark.skipif('True', reason='x')",
        ],
        &["test_ignored"],
        below,
    );
    each(
        &[
            "@skipIf(False, 'x')",
            "@skipUnless(True, 'x')",
            "@pytest.mark.skipif(None, reason='x')",
            "@pytest.mark.xfail(False, reason='x')",
        ],
        &NONE,
        below,
    );
    // From one condition to always is worse.
    let marked = |marks: &str| format!("{marks}\n{TEST}");
    let (never, some) = ("@skipif(False)", "@skipif(x)");
    let always = "@skipif(False)\n@skipif(True)";
    for (before, after) in [
        (never, always),
        (some, always),
        ("@xfail(x)", "@xfail(True)"),
    ] {
        let findings = edited("test_a.py", &marked(before), &marked(after));
        assert_eq!(findings.len(), 1, "{before}");
    }
    assert_eq!(edited("test_a.py", &marked(always), &marked(some)), NONE);
}

#[test]
fn the_variable_of_a_scope_and_that_of_one_test_are_two_things() {
    let two = format!("{TEST}def test_b():\n    assert g()\n");
    let with = |line: &str| edited("test_a.py", &two, &format!("{two}{line}\n"));
    each(
        &["__test__: bool = False", "__test__ = 0"],
        &[
            "test_ignored test_a test_a.py:1 new",
            "test_ignored test_b test_a.py:3 new",
        ],
        with,
    );
    each(
        &[
            "test_a.__test__ = False",
            "test_a.pytestmark = pytest.mark.skip",
        ],
        &OFF,
        with,
    );
    each(
        &[
            "x.__test__ = False",
            "test_a.x = False",
            "__test__: bool",
            "test_a.b.__test__ = False",
        ],
        &NONE,
        with,
    );
    let class = "class TestA:\n    def test_a(self): assert f() == 1\n";
    let off = format!("{class}TestA.__test__ = False\n");
    let ignored = ["test_ignored test_a test_a.py:2 new"];
    assert_eq!(edited("test_a.py", class, &off), ignored);
}

#[test]
fn only_pytest_itself_expects_errors_and_warnings() {
    let test = |line: &str| format!("def test_a():\n    {line}\n");
    let fewer = ["fewer_assertions test_a test_a.py:1 new 1->0 assertions"];
    each(
        &["logger.warns('a')", "self.x.raises(E)", "x().raises(E)"],
        &fewer,
        |line| edited("test_a.py", &test("assert x"), &test(line)),
    );
    let known = "import pytest as p\nfrom pytest import raises as fails\n";
    each(
        &["p.warns(W)", "fails(E)", "pytest.raises(E)"],
        &NONE,
        |line| {
            let (old, new) = (test("pytest.raises(E)"), test(line));
            edited(
                "test_a.py",
                &format!("{known}{old}"),
                &format!("{known}{new}"),
            )
        },
    );
}
