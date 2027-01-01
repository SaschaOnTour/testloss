//! Tests written for bats.

use super::{NONE, edited as edited_script};
use crate::support::Repo;

#[test]
fn a_deleted_bats_test_has_vanished() {
    let test = |name: &str| format!("@test {name} {{\n  run ls\n  [ \"$status\" -eq 0 ]\n}}\n");
    let old = [
        "#!/usr/bin/env bats\n",
        &test("\"lists 'a' {\""),
        &test("'b'"),
        &test("c d"),
    ]
    .concat();
    let repo = Repo::changed(&[("a.bats", &old)], &[("a.bats", &test("'b'"))]);
    assert_eq!(
        repo.findings(),
        [
            "test_vanished lists 'a' { a.bats:2 old 1->0 tests",
            "test_vanished c d a.bats:10 old 1->0 tests"
        ]
    );
    let function = "function listed { # @test\n  ls\n}\nother() {\n  ls\n}\n";
    assert_eq!(
        Repo::changed(&[("a.bats", function)], &[]).findings(),
        ["test_vanished listed a.bats:1 old 1->0 tests"]
    );
}

#[test]
fn a_skipped_bats_test_is_switched_off() {
    let test = |body: &str| format!("@test \"a\" {{\n  {body}\n  ls\n}}\n");
    let edited = |before: &str, after: &str| {
        Repo::changed(&[("a.bats", &test(before))], &[("a.bats", &test(after))]).findings()
    };
    let ignored = ["test_ignored a a.bats:1 new"];
    assert_eq!(edited("true", "skip"), ignored);
    assert_eq!(edited("true", "skip 'why'"), ignored);
    assert_eq!(edited("true", "if x; then skip; fi"), ignored);
    assert_eq!(edited("x || skip", "skip"), ignored);
    assert_eq!(edited("while skip; do x; done", "skip"), NONE);
    assert_eq!(edited("if skip; then x; fi", "skip"), NONE);
    for sometimes in [
        "x || skip",
        "if x; then skip; fi",
        "if x; then y; else skip; fi",
        "if x; then y; elif skip; then y; fi",
        "while x; do skip; done",
        "for x in y; do skip; done",
        "for ((;;)); do skip; done",
        "case x in y) skip ;; esac",
    ] {
        assert_eq!(edited(sometimes, "{ (skip); }"), ignored, "{sometimes}");
        assert_eq!(edited("skip", sometimes), NONE, "{sometimes}");
    }
    assert_eq!(edited("true", "echo skip"), NONE);
}

#[test]
fn a_bats_test_that_became_a_function_is_run_no_more() {
    let old = "@test\t\"test_a\" {\n  true\n}\n";
    let new = "test_a() {\n  true\n}\n";
    assert_eq!(
        Repo::changed(&[("a.bats", old)], &[("a.bats", new)]).findings(),
        ["test_attribute_lost test_a a.bats:1 new"]
    );
}

#[test]
fn what_only_resembles_a_bats_test_is_none() {
    let vanished = |file: &str, source: &str| Repo::changed(&[(file, source)], &[]).findings();
    assert_eq!(vanished("a.bats", "@tests {\n@test  {\n"), NONE);
    assert_eq!(vanished("a-test.sh", "listed() { # @test\n  ls\n}\n"), NONE);
}

#[test]
fn outside_bats_skip_is_a_command_like_any_other() {
    let edited = edited_script("test_a() { x; }\n", "test_a() { skip; }\n");
    assert_eq!(edited, NONE);
}

#[test]
fn the_brace_of_a_bats_test_can_stand_behind_any_blank() {
    for head in ["@test \"x\"\t{", "@test\t\"x\" \t {", "  @test  \"x\"   {"] {
        let script = format!("{head}\n  true\n}}\n");
        let gone = ["test_vanished x a.bats:1 old 1->0 tests"];
        assert_eq!(Repo::changed(&[("a.bats", &script)], &[]).findings(), gone);
    }
    // bats takes the last brace of the line for the one of the test, and then fails itself.
    for script in [
        "@test \"x\" { echo \" {\"; }\n",
        "@test \"x\"{\n  true\n}\n",
    ] {
        let repo = Repo::new(&[("a.bats", script)]);
        assert_eq!(repo.run(&["--base", "HEAD"]).code, 2, "{script}");
    }
}
