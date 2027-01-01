//! Tests written in Python.

mod marks;
mod scopes;

use crate::support::{Files, Repo};

const NONE: [&str; 0] = [];

fn changed(before: Files, after: Files) -> Vec<String> {
    Repo::changed(before, after).findings()
}

/// Changes the body of a method.
fn method(before: &str, after: &str) -> Vec<String> {
    let class = |body: &str| format!("class T(TestCase):\n    def test_a(self):\n{body}");
    changed(
        &[("test_a.py", &class(before))],
        &[("test_a.py", &class(after))],
    )
}

/// The checks that vanish when the file is emptied.
fn read(source: &str) -> Vec<String> {
    changed(&[("test_a.py", source)], &[("test_a.py", "")])
}

#[test]
fn a_deleted_method_is_not_offset_by_an_unrelated_new_one() {
    let class = "class T(TestCase):\n";
    let gone = "    def test_gone(self):\n        self.assertEqual(f(), 2)\n";
    let kept = "    async def test_kept(self):\n        pass\n";
    assert_eq!(
        changed(
            &[("a/test_a.py", &[class, kept, gone].concat())],
            &[
                ("a/test_a.py", &[class, kept].concat()),
                ("b_test.py", "def test_new():\n    assert g() == 1\n"),
            ]
        ),
        ["test_vanished test_gone a/test_a.py:4 old 1->0 tests"]
    );
}

#[test]
fn a_method_moved_to_another_class_or_file_is_no_loss() {
    let class = |name: &str| format!("class {name}:\n    def test_a(self):\n        assert f()\n");
    assert_eq!(
        changed(&[("test_a.py", &class("A"))], &[("test_a.py", &class("B"))]),
        NONE
    );
    assert_eq!(
        changed(
            &[("test_a.py", &class("A"))],
            &[("b/c_test.py", &class("B"))]
        ),
        NONE
    );
}

#[test]
fn one_of_two_methods_of_a_name_is_deleted() {
    let class =
        |name: &str| format!("class {name}:\n    def test_a(self):\n        assert {name}()\n");
    assert_eq!(
        changed(
            &[("test_a.py", &(class("A") + &class("B")))],
            &[("test_a.py", &class("B"))]
        ),
        ["test_vanished test_a test_a.py:2 old 2->1 tests"]
    );
}

#[test]
fn a_new_name_with_the_same_assertions_is_a_rename() {
    let test = |name: &str, text: &str| {
        format!("def {name}():\n    '''{text}'''\n    assert f(1,\n 2) == 3\n")
    };
    let repo = Repo::changed(
        &[("test_a.py", &test("test_old", "Old."))],
        &[(
            "test_a.py",
            &test("test_new", "New.").replace("1,\n 2", "1, 2,  # why\n"),
        )],
    );
    assert_eq!(repo.findings(), NONE);
    assert_eq!(
        repo.renames(),
        ["test_old test_a.py:1 -> test_new test_a.py:1"]
    );
    // Without assertions the body tells.
    let test = |name: &str| ("test_a.py", format!("def {name}():\n    run(1)\n"));
    let (old, new) = (test("test_old"), test("test_new"));
    let repo = Repo::changed(&[(old.0, &old.1)], &[(new.0, &new.1)]);
    assert_eq!(
        repo.renames(),
        ["test_old test_a.py:1 -> test_new test_a.py:1"]
    );
}

#[test]
fn a_comparison_that_became_a_condition_is_weaker() {
    let weaker = ["weaker_assertions test_a test_a.py:2 new 1->0 comparisons"];
    for (before, after) in [
        ("self.assertEqual(n, 2)", "self.assertTrue(n >= 2)"),
        ("assert n == 2", "assert n >= 2"),
        ("assert n is None", "assert not n"),
        ("assert m and n == 2", "assert m or n == 2"),
        ("assert n == 2", "assert n == True"),
        ("assert n == 2", "assert n and m"),
        ("self.assertEqual(n, 2)", "self.assertEqual(n, True)"),
        ("self.assertIs(n, x)", "self.assertFalse(n)"),
    ] {
        let body = |assertion: &str| format!("        {assertion}\n");
        assert_eq!(method(&body(before), &body(after)), weaker, "{before}");
        assert_eq!(method(&body(after), &body(before)), NONE, "{after}");
        assert_eq!(
            method(&body(before), &body("self.assert_two(n)")),
            NONE,
            "{before}"
        );
    }
}

#[test]
fn three_assertions_that_became_one_are_fewer() {
    let three = "        assert a\n        with self.assertRaises(E):\n            mock.assert_called_once()\n";
    assert_eq!(
        method(three, "        assert a\n"),
        ["fewer_assertions test_a test_a.py:2 new 3->1 assertions"]
    );
}

#[test]
fn a_method_is_known_by_its_class() {
    // The assertions alone would match the methods crosswise, and nothing would seem lost.
    let (one, three) = ("assert a", "assert a; assert b; assert c");
    let (new_one, new_three) = ("f(); assert a", "f(); assert a; assert b; assert c");
    let method = |body: &str| format!("    def test_x(self):\n        {body}\n");
    let classes =
        |a: &str, b: &str| format!("class TestA:\n{}class TestB:\n{}", method(a), method(b));
    assert_eq!(
        changed(
            &[("test_a.py", &classes(one, three))],
            &[("test_a.py", &classes(new_three, new_one))]
        ),
        ["fewer_assertions test_x test_a.py:5 new 3->1 assertions"]
    );
    let beside =
        |a: &str, b: &str| format!("class TestA:\n{}def test_x(self):\n    {b}\n", method(a));
    assert_eq!(
        changed(
            &[("test_a.py", &beside(one, three))],
            &[("test_a.py", &beside(new_three, new_one))]
        ),
        ["fewer_assertions test_x test_a.py:4 new 3->1 assertions"]
    );
}

#[test]
fn assertions_that_moved_into_a_helper_are_reported_with_it() {
    let old = "def test_a():\n    assert f()\n    assert g()\n";
    for call in ["check()", "assert check()"] {
        let new = format!(
            "def test_a():\n    assert f()\n    {call}\ndef check():\n    assert g()\n    assert h()\n"
        );
        let new = new.replacen("    assert f()\n", "", 1);
        let repo = Repo::changed(&[("test_a.py", old)], &[("test_a.py", &new)]);
        let text = repo.run(&["--base", "HEAD"]).stdout;
        let hint = "now calls check, which holds 2 assertions (test_a.py:3)";
        assert!(text.contains(hint), "{text}");
    }
}

#[test]
fn brackets_can_stand_a_thousand_deep() {
    let nested = |open: &str, close: &str, depth: usize| {
        format!("x = {}{}\n", open.repeat(depth), close.repeat(depth))
    };
    for (open, close) in [("(", ")"), ("[", "]"), ("{", "}")] {
        let beside = format!("{open}{close}, ").repeat(1001);
        let fine = nested(open, close, 1000) + "y = (" + &beside + ")\n";
        assert_eq!(changed(&[], &[("test_a.py", &fine)]), NONE);
        // What is closed counts no more, and nothing but what is closed.
        let deeper = nested(&format!("{open}{open}{close}, "), close, 1001);
        let run = Repo::changed(&[], &[("test_a.py", &deeper)]).run(&["--base", "HEAD"]);
        assert!(run.stderr.contains("too deep"), "{}", run.stderr);
        let deeper = nested(open, close, 1001);
        let run = Repo::changed(&[], &[("test_a.py", &deeper)]).run(&["--base", "HEAD"]);
        assert_eq!(run.code, 2);
        let said = "test_a.py:1:1005: brackets stand too deep in each other";
        assert!(run.stderr.contains(said), "{}", run.stderr);
    }
}

#[test]
fn a_test_in_a_string_or_a_comment_is_none() {
    let source = "TEXT = '''\ndef test_x():\n    assert True\n'''\n# def test_y(): assert True\nf\"{assert_x}\"\n";
    assert_eq!(read(source), NONE);
}

#[test]
fn only_files_that_match_a_pattern_hold_tests() {
    let source = "def test_connection():\n    assert ping()\n";
    assert_eq!(changed(&[("src/net.py", source)], &[]), NONE);
    let settings = ("testloss.toml", "[python]\nfiles = [\"checks/*.py\"]\n");
    assert_eq!(
        changed(
            &[settings, ("checks/net.py", source), ("test_a.py", source)],
            &[settings]
        ),
        [
            "test_vanished test_connection checks/net.py:1 old 2->0 tests",
            "test_vanished test_connection test_a.py:1 old 2->0 tests"
        ]
    );
}

#[test]
fn a_function_that_asserts_is_a_helper() {
    assert_eq!(
        read(
            "def check(x):\n    def inner():\n        assert x\n    assert y\n    lambda: assert_z()\n"
        ),
        [
            "helper_vanished check test_a.py:1 old 2->0 assertions",
            "helper_vanished inner test_a.py:2 old 1->0 assertions"
        ]
    );
}

#[test]
fn a_configured_name_asserts() {
    let settings = ("testloss.toml", "assertions = [\"raises\"]\n");
    let source = "def check():\n    with pytest.raises(E):\n        f(f())\n";
    assert_eq!(
        changed(&[settings, ("test_a.py", source)], &[settings]),
        ["helper_vanished check test_a.py:1 old 1->0 assertions"]
    );
}

#[test]
fn a_file_that_does_not_parse_is_an_error_that_names_it() {
    let repo = Repo::changed(&[], &[("test_a.py", "x = 1\ndef test_a(:\n")]);
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!((run.code, run.stdout.as_str()), (2, ""));
    assert!(run.stderr.contains("test_a.py:2:12: "), "{}", run.stderr);
    let repo = Repo::new(&[]);
    repo.write("test_a.py", b"# ok\n# \xc3\xa4\xff\n");
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("test_a.py:2:4: "), "{}", run.stderr);
}

#[test]
fn a_test_in_python_does_not_stand_for_one_in_rust() {
    assert_eq!(
        changed(
            &[("a.rs", "#[test]\nfn test_a() {}\n")],
            &[("test_a.py", "def test_a():\n    pass\n")]
        ),
        ["test_vanished test_a a.rs:2 old 1->0 tests"]
    );
}
