//! What keeps a shell test or its assertions from running.

use super::{NONE, changed, each, edited, reasons};

const FILE: &str = "a-test.sh";
const TEST: &str = "test_a() { assert_x; }\n";
const BEHIND: &str = "it stands behind an `exit`, or in a branch that is never taken";

#[test]
fn a_test_behind_an_exit_does_not_run() {
    let off = ["test_ignored test_a a-test.sh:2 new"];
    for before in ["exit 0\n", "exit\n", "true; exit 0\n", "{ exit; }\n"] {
        let new = format!("{before}{TEST}");
        assert_eq!(edited(FILE, TEST, &new), off, "{before}");
    }
    for before in [
        "x || exit 0\n",
        "if x; then exit 0; fi\n",
        "(exit 0)\n",
        "f() { exit 0; }\n",
        "exit 0 | x\n",
    ] {
        let new = format!("{before}{TEST}");
        assert_eq!(edited(FILE, TEST, &new), NONE, "{before}");
    }
    assert_eq!(
        reasons(&[(FILE, TEST)], &[(FILE, &format!("exit 0\n{TEST}"))]),
        [BEHIND]
    );
}

#[test]
fn a_test_that_is_only_called_behind_an_exit_does_not_run() {
    let old = format!("{TEST}test_a\n");
    let off = ["test_ignored test_a a-test.sh:1 new"];
    assert_eq!(edited(FILE, &old, &format!("{TEST}exit 0\ntest_a\n")), off);
    assert_eq!(
        edited(FILE, &old, &format!("{TEST}if false; then test_a; fi\n")),
        off
    );
    assert_eq!(
        edited(FILE, &old, &format!("{TEST}test_a\nexit 0\ntest_a\n")),
        NONE
    );
    assert_eq!(
        edited(FILE, &old, &format!("{TEST}. ./lib.sh\nrun_all\nexit 0\n")),
        NONE
    );
}

#[test]
fn a_test_that_another_function_calls_may_run() {
    let old = format!("{TEST}all() {{ test_a; }}\nall\n");
    assert_eq!(edited(FILE, &old, &format!("{old}exit 0\ntest_a\n")), NONE);
}

#[test]
fn a_case_behind_an_exit_does_not_run() {
    let settings = ("testloss.toml", "[shell.helpers]\n\"a.sh\" = [\"run\"]\n");
    let files = |source| [settings, ("a.sh", source)];
    let off = ["test_ignored run x a.sh:2 new"];
    assert_eq!(changed(&files("run x\n"), &files("exit 0\nrun x\n")), off);
    assert_eq!(
        changed(&files("run x\n"), &files("while false; do\nrun x; done\n")),
        off
    );
    assert_eq!(
        changed(&files("run x\n"), &files("if x; then\nrun x; fi\n")),
        NONE
    );
    assert_eq!(
        changed(
            &files("run x\n"),
            &files("if false; then y; else\nrun x; fi\n")
        ),
        NONE
    );
}

/// Such a script cuts out one part of itself and runs it, so what stands behind its `exit` runs.
#[test]
fn a_script_that_runs_what_it_wrote_may_run_what_follows_its_exit() {
    let after = |before: &str| edited(FILE, TEST, &format!("{before}\nexit\n{TEST}"));
    each(
        &[
            "sed -n 9p \"$0\" > \"$S/x\"; source \"$S/x\"",
            "sed -n 9p \"$0\" >> x || exit 1\nif a; then . x; fi",
            "sed -n 9p \"$0\" >| x\nbash -n x\nbash x",
            "sed -n 9p \"$0\" &> x\nsh x",
        ],
        &NONE,
        |before| after(before),
    );
    for before in [
        "a > x; source y",
        "a > x; b x",
        "a > x; b sh x",
        "source x; a > x",
        "a < x; source x",
        "a 2>&1; source x",
        "a <<< x; source x",
        "f() { a > x; source x; }",
    ] {
        assert_eq!(after(before).len(), 1, "{before}");
    }
}

#[test]
fn an_assertion_behind_a_return_is_not_reached() {
    let test = |body: &str| format!("test_a() {{\n{body}\n}}\n");
    let old = test("assert_x");
    each(
        &[
            "return\nassert_x",
            "return 0; assert_x",
            "exit 0\nassert_x",
            "if false; then assert_x; fi",
        ],
        &["fewer_assertions test_a a-test.sh:1 new 1->0 assertions"],
        |body| edited(FILE, &old, &test(body)),
    );
    each(
        &[
            "x && return\nassert_x",
            "if x; then return; fi\nassert_x",
            "until false; do assert_x; done",
            "if false || x; then assert_x; fi",
        ],
        &NONE,
        |body| edited(FILE, &old, &test(body)),
    );
    // `true` makes sure of a success, and `false` of a failure.
    for (command, is_reached) in [
        ("x || true && assert_x", true),
        ("x && false || assert_x", true),
        ("x || true || assert_x", false),
        ("x && false && assert_x", false),
    ] {
        let lost = usize::from(!is_reached);
        assert_eq!(edited(FILE, &old, &test(command)).len(), lost, "{command}");
    }
    let bats = |body: &str| format!("@test \"a\" {{\n{body}\nassert_x\n}}\n");
    assert_eq!(edited("a.bats", &bats("true"), &bats("return 0")).len(), 1);
    // The skip is not reached either.
    assert_eq!(
        edited("a.bats", &bats("return"), &bats("return\nskip")),
        NONE
    );
}

#[test]
fn the_report_says_why_a_case_does_not_run_and_an_assertion_does_not_count() {
    let settings = ("testloss.toml", "[shell.helpers]\n\"a.sh\" = [\"run\"]\n");
    assert_eq!(
        reasons(
            &[settings, ("a.sh", "run x\n")],
            &[settings, ("a.sh", "exit\nrun x\n")]
        ),
        [BEHIND]
    );
    let idle = "test_a() { return; assert_x; assert_x; }\n";
    assert_eq!(
        reasons(&[(FILE, TEST)], &[(FILE, idle)]),
        ["assertions that are never reached or compare constants are not counted, here 2"]
    );
}
