//! Which new test a vanished one is called by now (INV-11).

use super::support::Repo;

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

/// How many renames there are if a test asserts this and one of another name asserts that.
fn renames_between(old: &str, new: &str) -> usize {
    let (renames, findings) = renames(&test("a", old), &[("src/lib.rs", &test("b", new))]);
    assert_eq!(renames.len() + findings.len(), 1, "{old} {new}");
    renames.len()
}

#[test]
fn a_check_of_something_else_is_no_rename() {
    for (old, new) in [
        ("user.assert_valid();", "order.assert_valid();"),
        ("f(1).assert_valid();", "f(2).assert_valid();"),
        ("assert_impl::<A>();", "assert_impl::<B>();"),
        ("a::assert_valid();", "b::assert_valid();"),
        ("(!user).assert_valid();", "user.assert_valid();"),
        ("!user.assert_valid();", "user.assert_valid();"),
    ] {
        assert_eq!(renames_between(old, new), 0, "{old} {new}");
    }
}

#[test]
fn what_stands_around_a_check_does_not_belong_to_it() {
    for (old, new) in [
        ("user.assert_valid();", "g(); user.assert_valid();"),
        ("user.assert_valid();", "if x { g() } user.assert_valid();"),
        ("user.assert_valid();", "let y = user.assert_valid();"),
        ("user.assert_valid();", "#[allow(x)] user.assert_valid();"),
        ("user.assert_valid(x, );", "f(1, user.assert_valid(x));"),
        (
            "user.assert_valid();",
            "match x { _ => user.assert_valid() }",
        ),
    ] {
        assert_eq!(renames_between(old, new), 1, "{old} {new}");
    }
}

#[test]
fn a_new_test_goes_to_the_old_one_that_fits_no_other() {
    // `a` fits both new tests and `b` only the first one.
    let old = [
        test("a", "assert!(x);"),
        test("b", "assert!(x); assert!(y);"),
    ]
    .concat();
    let new = |first: &str, second: &str| {
        [
            test(first, "f(); assert!(x); assert!(y);"),
            test(second, "f(); assert!(x); assert!(z);"),
        ]
        .concat()
    };
    for (first, second) in [("c", "d"), ("e", "d")] {
        let (renames, findings) = renames(&old, &[("src/lib.rs", &new(first, second))]);
        assert_eq!(renames.len(), 2, "{renames:?}");
        assert!(findings.is_empty(), "{findings:?}");
    }
}

#[test]
fn a_whole_chain_of_new_tests_changes_hands_if_need_be() {
    let body = |names: &[&str]| {
        let assertions = names.iter().map(|name| format!("assert!({name});"));
        format!("f(); {}", assertions.collect::<String>())
    };
    // Each old one fits its own new one and the next, and the last one fits only the first.
    let old = [
        test("a", "assert!(p);"),
        test("b", "assert!(q);"),
        test("c", "assert!(r);"),
        test("d", "assert!(p); assert!(o);"),
    ];
    let new = [
        test("n1", &body(&["p", "o"])),
        test("n2", &body(&["p", "q"])),
        test("n3", &body(&["q", "r"])),
        test("n4", &body(&["r"])),
    ];
    let (renames, findings) = renames(&old.concat(), &[("src/lib.rs", &new.concat())]);
    assert_eq!(renames.len(), 4, "{renames:?}");
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn a_function_that_checked_nothing_does_not_stand_in_the_way_of_a_rename() {
    let plain = |name: &str, body: &str| format!("fn {name}() {{ {body} }}\n");
    let old = [test("a", "assert!(x);"), plain("b", "g();")].concat();
    let (named, findings) = renames(&old, &[("src/lib.rs", &test("b", "assert!(x);"))]);
    assert_eq!(named.len(), 1);
    assert!(findings.is_empty(), "{findings:?}");
    let old = [plain("a", "assert!(x);"), plain("b", "g();")].concat();
    let (named, findings) = renames(&old, &[("src/lib.rs", &plain("b", "g(); assert!(x);"))]);
    assert_eq!(named.len(), 1);
    assert!(findings.is_empty(), "{findings:?}");
    // One that is still there as it was is not what became of a test of its name.
    let both = [test("a", "assert!(x);"), plain("a", "g();")].concat();
    let new = [plain("a", "g();"), test("c", "assert!(x);")].concat();
    let (named, findings) = renames(&both, &[("src/lib.rs", &new)]);
    assert_eq!(named.len(), 1);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn a_helper_that_is_gone_is_not_taken_for_a_function_that_stayed() {
    let helper = "fn read() { assert!(x); }\n";
    let stayed = |body: &str| format!("fn read() {{ {body} }}\n");
    let (old, new) = (stayed("g();"), stayed("g(); h();"));
    let repo = Repo::changed(&[("a.rs", helper), ("b.rs", &old)], &[("b.rs", &new)]);
    let gone = ["helper_vanished read a.rs old 1->0 assertions"];
    assert_eq!(repo.findings_without_lines(), gone);
}

#[test]
fn a_test_keeps_its_assertions_when_a_function_takes_its_name() {
    let old = "#[test]\nfn round() { let v = f(); assert_eq!(show(v), 1); }\n";
    let plain = "fn round(s: &str) -> String { s.trim() }\n";
    let same = old.replace("fn round", "fn a_round");
    let (renames, findings) = renames(old, &[("src/lib.rs", &format!("{plain}{same}"))]);
    assert_eq!((renames.len(), findings), (1, vec![]));
}

/// A new test that holds the same does not make up for it.
#[test]
fn a_test_that_lost_its_attribute_is_found_by_what_it_asserts() {
    let old = "#[test]\nfn a() { assert!(x); assert!(y); }\n";
    let new =
        "fn a() { assert!(x); assert!(z); }\n#[test]\nfn b() { f(); assert!(x); assert!(y); }\n";
    let (renames, findings) = renames(old, &[("src/lib.rs", new)]);
    assert_eq!(renames, Vec::<String>::new());
    assert!(
        findings[0].starts_with("test_attribute_lost a"),
        "{findings:?}"
    );
}

/// What stands in another file with the same assertions goes before what only has the same file.
#[test]
fn a_test_that_moved_is_not_taken_for_a_new_one_in_its_old_place() {
    let old = test("empty", "let p = f(1); assert!(x); assert!(y);");
    let moved = test("empty", "let p = f(2); assert!(x); assert!(y);");
    let (renames, findings) = renames(
        &old,
        &[
            ("src/lexer.rs", &moved),
            ("src/lib.rs", &test("empty", "assert!(z);")),
        ],
    );
    assert_eq!((renames, findings), (vec![], vec![]));
}

#[test]
fn a_helper_whose_name_a_test_takes_is_still_there() {
    let old = "fn check() { assert!(x); }\n";
    let new = "#[test]\nfn check() { assert!(y); }\n";
    let (renames, findings) = renames(old, &[("src/lib.rs", new)]);
    assert_eq!((renames, findings), (vec![], vec![]));
}
