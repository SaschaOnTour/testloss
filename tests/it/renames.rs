//! Which new test a vanished one is called by now (INV-11).

use crate::support::Repo;

fn test(name: &str, body: &str) -> String {
    format!("#[test]\nfn {name}() {{\n{body}\n}}\n")
}

fn renames(before: &str, after: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    let repo = Repo::changed(&[("src/lib.rs", before)], after);
    (repo.renames(), repo.findings_without_lines())
}

#[test]
fn the_new_test_that_does_the_same_is_named_and_not_the_shortest() {
    let old = test(
        "at_ceiling",
        "let s = score(300); round(s); assert!(s.abs() < 1.0);",
    );
    let guard = test("zero_guard", "let s = other(0); assert!(s.abs() < 1.0);");
    let same = test(
        "at_limit",
        "let s = score(400); round(s); assert!(s.abs() < 1.0); assert!(s > 0.0);",
    );
    let (renames, findings) = renames(&old, &[("src/lib.rs", &format!("{guard}{same}"))]);
    assert_eq!(
        renames,
        ["at_ceiling src/lib.rs:2 -> at_limit src/lib.rs:6"]
    );
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn one_new_test_does_not_stand_for_two_old_ones() {
    // Once with an equal body, once with equal assertions only.
    for (body, new) in [
        ("run();", "run();"),
        ("assert!(x);", "let y = 1; assert!(x);"),
    ] {
        let old = [test("a", body), test("b", body)].concat();
        let (renames, findings) = renames(&old, &[("src/lib.rs", &test("c", new))]);
        assert_eq!(renames, ["a src/lib.rs:2 -> c src/lib.rs:2"]);
        assert_eq!(findings, ["test_vanished b src/lib.rs old 1->0 tests"]);
    }
}

#[test]
fn a_new_test_can_hold_the_assertions_of_two_old_ones() {
    let old = [test("a", "assert!(x);"), test("b", "assert!(y);")].concat();
    let both = test("both", "assert!(x); assert!(y);");
    let (renames, findings) = renames(&old, &[("src/lib.rs", &both)]);
    assert_eq!(renames.len(), 2);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn a_new_name_with_one_assertion_less_has_vanished() {
    let old = test("a", "assert!(x); assert!(y);");
    let (renames, findings) = renames(&old, &[("src/lib.rs", &test("b", "assert!(x);"))]);
    assert!(renames.is_empty(), "{renames:?}");
    assert_eq!(findings, ["test_vanished a src/lib.rs old 1->0 tests"]);
}

#[test]
fn a_test_without_assertions_is_renamed_only_with_its_body() {
    let old = test("a", "run().unwrap();");
    let (same, _) = renames(&old, &[("src/lib.rs", &test("b", "run().unwrap();"))]);
    assert_eq!(same.len(), 1);
    let (none, findings) = renames(&old, &[("src/lib.rs", &test("b", "walk().unwrap();"))]);
    assert!(none.is_empty(), "{none:?}");
    assert_eq!(findings, ["test_vanished a src/lib.rs old 1->0 tests"]);
}

#[test]
fn a_python_or_shell_test_without_assertions_is_renamed_only_with_its_body() {
    for (file, [old, same, other]) in [
        (
            "test_a.py",
            [
                "def test_a():\n    run()\n",
                "def test_b():\n    run()\n",
                "def test_b():\n    walk()\n",
            ],
        ),
        (
            "a-test.sh",
            [
                "test_a() {\n  run\n}\ntest_a\n",
                "test_b() {\n  run\n}\ntest_b\n",
                "test_b() {\n  walk\n}\ntest_b\n",
            ],
        ),
    ] {
        let changed = |new| Repo::changed(&[(file, old)], &[(file, new)]);
        let renamed = [format!("test_a {file}:1 -> test_b {file}:1")];
        assert_eq!(changed(same).renames(), renamed);
        assert!(changed(other).renames().is_empty(), "{file}");
    }
}

#[test]
fn a_new_python_test_that_asserts_something_else_is_no_new_name() {
    let test = |name: &str, body: &str| format!("def {name}(case):\n    {body}\n");
    let old = test("test_a", "case.assertEqual(f(), 1)");
    let renames = |body: &str| {
        let files = [("test_a.py", test("test_b", body))];
        let files = files.each_ref().map(|(path, text)| (*path, text.as_str()));
        Repo::changed(&[("test_a.py", &old)], &files).renames()
    };
    let same = renames("y = 1; case.assertEqual(f(), 1)");
    assert_eq!(same, ["test_a test_a.py:1 -> test_b test_a.py:1"]);
    let other = renames("y = 1; case.assertEqual(f(), 2)");
    assert!(other.is_empty(), "{other:?}");
}

#[test]
fn a_renamed_test_can_be_switched_off() {
    let old = "#[test]\n#[should_panic]\nfn a() {\n    assert!(x);\n}\n";
    let new = "#[test]\n#[ignore]\nfn b() {\n    assert!(x);\n}\n";
    let (renames, findings) = renames(old, &[("src/lib.rs", new)]);
    assert_eq!(renames.len(), 1);
    assert_eq!(
        findings,
        [
            "test_ignored b src/lib.rs new",
            "should_panic_lost b src/lib.rs new"
        ]
    );
}

#[test]
fn a_renamed_asserting_helper_is_no_loss() {
    let old = "fn check(n: u8) {\n    assert!(n > 0);\n}\n";
    let (renames, findings) = renames(old, &[("src/lib.rs", &old.replace("check", "verify"))]);
    assert_eq!(renames, ["check src/lib.rs:1 -> verify src/lib.rs:1"]);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn a_body_that_differs_in_a_bracket_or_a_space_is_another_one() {
    let vanished = ["test_vanished a src/lib.rs old 1->0 tests"];
    for (old, new) in [
        ("m!(a (b));", "m!(a b);"),
        ("m!([a]);", "m!((a));"),
        ("m!({a});", "m!([a]);"),
        ("m!(a b);", "m!(ab);"),
        ("", ""),
    ] {
        let (renames, findings) = renames(&test("a", old), &[("src/lib.rs", &test("b", new))]);
        assert!(renames.is_empty(), "{old} {new}");
        assert_eq!(findings, vanished, "{old} {new}");
    }
}

#[test]
fn a_new_test_in_the_same_file_goes_before_one_elsewhere() {
    let new = |name: &str| test(name, "let y = 1; assert!(x);");
    let files = [("a.rs", new("there")), ("src/lib.rs", new("here"))];
    let files = files.each_ref().map(|(path, text)| (*path, text.as_str()));
    let (renames, _) = renames(&test("a", "assert!(x);"), &files);
    assert_eq!(renames, ["a src/lib.rs:2 -> here src/lib.rs:2"]);
}
