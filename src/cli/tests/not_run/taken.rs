//! Tests whose name something else has in the end (INV-13).

use super::python::TEST;
use super::{NONE, each, edited, reasons};

const IGNORED: [&str; 1] = ["test_ignored"];

fn kinds(findings: &[String]) -> Vec<String> {
    let kinds = findings.iter().filter_map(|one| one.split(' ').next());
    kinds.map(str::to_owned).collect()
}

/// What is found if this follows the test.
fn followed_by(behind: &str) -> Vec<String> {
    let new = format!("import pytest\n{TEST}{behind}\n");
    kinds(&edited("test_a.py", TEST, &new))
}

/// What takes the name of the test, at least in some runs.
const TAKEN: &[&str] = &[
    "test_a = None",
    "del test_a",
    "from b import test_a",
    "class test_a: pass",
    "test_a, y = 1, 2",
    "test_a: int = 1",
    "test_a = pytest.mark.skip(test_a)",
    "test_a = pytest.mark.skip(reason='y')(test_a)",
    "if True:\n    test_a = None",
    // Only in some runs.
    "if y:\n    test_a = None",
    "if y:\n    def test_a(): pass",
    "try:\n    from b import test_a\nexcept ImportError:\n    pass",
];

/// What leaves the test its name.
const NOT_TAKEN: &[&str] = &[
    "test_a = pytest.mark.slow(test_a)",
    "test_a = wrapped(test_a)",
    "test_a = wrapped(test_a, test_a)",
    "if y:\n    test_a = wrapped(test_a)",
    "test_b = test_a",
    // It gives the name no value.
    "test_a: object",
    "if False:\n    test_a = None",
    "if False:\n    del test_a",
    "if y:\n    if False:\n        def test_a(): pass",
    "test_a.y = 1",
    "test_a.y[0] = 1",
    "print(test_a)",
    "def y():\n    test_a = 1",
    "y = [test_a for test_a in z]",
];

#[test]
fn a_python_test_whose_name_is_given_away_does_not_run() {
    each(TAKEN, &IGNORED, followed_by);
    each(NOT_TAKEN, &NONE, followed_by);
}

/// What some runs skip already is lost only if no run has it any more.
#[test]
fn a_name_given_away_in_each_run_is_more_than_in_some() {
    let test = |behind: &str| {
        format!("import pytest\n@pytest.mark.skipif(z, reason='y')\n{TEST}{behind}\n")
    };
    let after = |behind: &str| kinds(&edited("test_a.py", &test(""), &test(behind)));
    assert_eq!(after("test_a = None"), IGNORED);
    assert_eq!(after("test_a = None\nif y:\n    test_a = None"), IGNORED);
    assert_eq!(after("if True:\n    test_a = None"), IGNORED);
    assert_eq!(after("if y:\n    test_a = None"), NONE);
    assert_eq!(after("for test_a in y: pass"), NONE);
}

#[test]
fn a_method_whose_name_is_given_away_does_not_run() {
    let class =
        |behind: &str| format!("class TestA:\n    def test_a(self):\n        assert x\n{behind}");
    let after = |behind: &str| kinds(&edited("test_a.py", &class(""), &class(behind)));
    assert_eq!(after("    test_a = None\n"), IGNORED);
    assert_eq!(after("    del test_a\n"), IGNORED);
    assert_eq!(after("test_a = None\n"), NONE);
}

/// The script with this behind its test.
fn script(behind: &str) -> String {
    format!("test_a() {{\n  assert_x\n}}\n{behind}\n")
}

#[test]
fn a_shell_function_that_a_later_one_replaces_does_not_run() {
    let after = |behind: &str| kinds(&edited("a_test.sh", &script("test_a"), &script(behind)));
    each(
        &[
            "test_a() { y; }\ntest_a",
            "function test_a { y; }\ntest_a",
            "y\ntest_a() { y; }\ntest_a",
            "test_b() { y; }\ntest_a() { y; }\ntest_b\ntest_a",
            // Neither of these calls it before.
            "y() { test_a; }\ntest_a() { y; }\ntest_a",
            "if false; then test_a; fi\ntest_a() { y; }\ntest_a",
        ],
        &IGNORED,
        after,
    );
    each(
        &[
            // It ran before.
            "test_a\ntest_a() { y; }\ntest_a",
            "all() { test_a; }\nall\ntest_a() { y; }\ntest_a",
            "if y; then test_a() { y; }; fi\ntest_a",
            "y && test_a() { y; }\ntest_a",
            "(test_a() { y; })\ntest_a",
            "y() { test_a() { y; }; }\ntest_a",
        ],
        &NONE,
        after,
    );
}

#[test]
fn the_report_says_that_the_name_was_taken() {
    let python = format!("{TEST}test_a = None\n");
    let shell = script("test_a() { y; }\ntest_a");
    assert_eq!(
        reasons(&[("test_a.py", TEST)], &[("test_a.py", &python)]),
        ["something else of the same name follows and takes its place"]
    );
    assert_eq!(
        reasons(
            &[("a_test.sh", &script("test_a"))],
            &[("a_test.sh", &shell)]
        ),
        ["something else of the same name follows and takes its place"]
    );
}
