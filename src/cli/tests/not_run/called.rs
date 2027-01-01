//! A shell function runs when there is a way from the script to it, through the functions it calls.

use super::{NONE, changed, each, edited, reasons};

const FILE: &str = "a-test.sh";
const TWO: &str = "test_a() { assert_x; }\ntest_b() { assert_y; }\n";
const A: &str = "test_ignored test_a a-test.sh:1 new";
const B: &str = "test_ignored test_b a-test.sh:2 new";

/// The findings if the script with two tests ends in this way, and ended in that way before.
fn ending(before: &str, after: &str) -> Vec<String> {
    let script = |end: &str| format!("{TWO}{end}\n");
    edited(FILE, &script(before), &script(after))
}

/// What is said of the finding if the script calls both tests and then ends in this way.
fn reason(after: &str) -> Vec<String> {
    let script = |end: &str| format!("{TWO}{end}\n");
    reasons(
        &[(FILE, &script("test_a\ntest_b"))],
        &[(FILE, &script(after))],
    )
}

#[test]
fn what_is_cut_off_is_so_through_every_function() {
    for (new, lost) in [
        (
            "main() { test_a; test_b; }\nexit 0\nmain \"$@\"",
            &[A, B][..],
        ),
        ("main() { test_a; test_b; }\nfalse && main", &[A, B]),
        ("main() { test_a; return; test_b; }\nmain", &[B]),
        ("main() { test_a; false && test_b; }\nmain", &[B]),
        (
            "all() { test_a; test_b; }\nmain() { all; }\nexit\nmain",
            &[A, B],
        ),
        (
            "all() { test_b; }\nmain() { test_a; return; all; }\nmain",
            &[B],
        ),
        ("exit\nfor t in test_a test_b; do \"$t\"; done", &[A, B]),
        ("exit\nfor t in $(declare -F); do \"$t\"; done", &[A, B]),
        ("exit\nfor i in a b; do test_$i; done", &[A, B]),
        ("main() { test_a; test_b; }\nx || main", &[]),
        (
            "all() { test_b; }\nmain() { test_a; all; }\nmain\nexit\nall",
            &[],
        ),
    ] {
        assert_eq!(
            ending("main() { test_a; test_b; }\nmain", new),
            lost,
            "{new}"
        );
    }
}

#[test]
fn a_test_that_is_called_no_more_does_not_run() {
    each(
        &[
            "test_a",
            "test_a\n# test_b",
            "test_a\necho 'done'",
            "main() { test_a; }\nmain",
            "run() { \"$@\"; }\nrun test_a",
            "for t in test_a; do \"$t\"; done",
            "T=/tmp/test_$$\ntest_a",
            "T=\"$HOME/test_$$.log\"\ntest_a",
            "T=\"test_$$\"\ntest_a",
            "T=test_$RANDOM; U=test_${RANDOM}; V=test_$BASHPID\ntest_a",
            "x --name \"test_$(date +%s)\"; y test_$(mktemp -u); z test_$(uuidgen)\ntest_a",
            "T=\"test_$EPOCHSECONDS\"\ntest_a",
            "ls test_*.log test_.log; cat \"test_$i.txt\"\ntest_a",
            "rm -rf test_*\ntest_a",
            "x /tmp/test_$i; y ./test_$i; z \"${D}/test_$i\"; x ~/test_$i\ntest_a",
            "x ${y}_c\ntest_a",
            "declare -f log >/dev/null || x\ntest_a",
            "declare -F \"$1\" >/dev/null || x\ntest_a",
            "for i in 1 2; do test_x_$i; done\ntest_a",
            ". ./lib.sh\ntest_a",
        ],
        &[B],
        |new| ending("test_a\ntest_b", new),
    );
    for all in ["", "main() { test_a; test_b; }"] {
        assert_eq!(ending("main() { test_a; test_b; }\nmain", all), [A, B]);
    }
}

#[test]
fn what_only_speaks_of_a_test_does_not_call_it() {
    each(
        &[
            "test_a; echo test_b",
            "test_a; echo '$(test_b)'",
            "test_a; echo '`test_b`' '<(test_b)'",
            "test_a; echo \"\\$(test_b)\"",
            "test_a; echo '$(x)' test_b \"$(x)\"",
            "test_a; echo \"SKIP test_b: flaky\" >&2",
            "test_a; printf '%s\\n' test_b",
            "test_a; unset -f test_b",
        ],
        &[B],
        |new| ending("test_a\ntest_b", new),
    );
    each(
        &[
            "test_a; echo \"$(test_b)\"",
            "test_a; echo `test_b`",
            "test_a; echo 'x' \"${x:-$(test_b)}\"",
            "test_a; echo <(test_b)",
            "echo test_a test_b | xargs -n 1 run",
            "{ echo test_a; echo test_b; } | while read -r t; do \"$t\"; done",
            "{ echo test_a; echo test_b; } > list; while read -r t; do \"$t\"; done < list",
            "echo test_a test_b > list; while read -r t; do \"$t\"; done < list",
            "all() { echo test_a test_b; }\nfor t in $(all); do \"$t\"; done",
        ],
        &NONE,
        |new| ending("test_a\ntest_b", new),
    );
}

#[test]
fn a_test_whose_name_stands_in_a_command_that_is_reached_runs() {
    each(
        &[
            "run() { \"$@\"; }\nrun test_a; run test_b",
            "for t in test_a test_b; do \"$t\"; done",
            "x=$(test_a); [[ $(test_b) ]]",
            "tests=(test_a test_b)\n\"${tests[@]}\"",
            "tests=('test_a:one' 'test_b:two')\nfor t in \"${tests[@]}\"; do \"${t%%:*}\"; done",
            "all() { test_a; test_b; }\n\"${1:-all}\"",
            "trap test_b EXIT; test_a",
            // One that calls itself is looked at once.
            "main() { test_a; test_b; main; }\nmain",
            "case $(test_b) in x) test_a ;; esac",
            "(( $(test_b) > 1 )) && test_a",
            "test_a\nwhile read -r x; do y; done < <(test_b)",
            "while read -r t; do \"$t\"; done <<E\ntest_a\ntest_b\nE",
            "say() { read -r x; } < <(test_b)\nsay; test_a",
        ],
        &NONE,
        |new| ending("test_a\ntest_b", new),
    );
}

/// The parser reads no `x=<(…)` within a `$(…)`, so that is put in other words first.
#[test]
fn a_call_beside_a_value_that_is_a_process_is_seen() {
    for call in [
        "z=$(test_a y=<(w))",
        "z=$(y=<(w) test_a)",
        "z=$(diff <(test_a) y)",
        "z=$(y=<(w) u=<(v; (w)) test_a)",
    ] {
        assert_eq!(ending("test_a", call), NONE, "{call}");
    }
}

#[test]
fn a_test_that_the_script_looks_for_runs() {
    each(
        &[
            "test_a\nfor t in $(declare -F | cut -c12-); do \"$t\"; done",
            "test_a\ndeclare -F > all\nwhile read -r _ _ t; do \"$t\"; done < all",
            "test_a\nfor t in $(compgen -A function); do \"$t\"; done",
            "test_a\nfor t in $(grep -o '^test_[a-z]*' \"$0\"); do \"$t\"; done",
            "test_a\nfor t in $(sed -n 's/^\\(test_.*\\)() {.*/\\1/p' \"$0\"); do $t; done",
            "for i in a b; do test_$i; done",
            "for t in test_{a..b}; do \"$t\"; done",
            "for t in $(grep -o \"^test_[a-z]\" \"$0\"); do \"$t\"; done",
            "grep -o '^test_\\w*' \"$0\" | while read -r t; do \"$t\"; done",
            "for t in $(x '^test_'|./y.sh); do \"$t\"; done",
            "x '^test_' \"$0\" | while read -r t; do \"$t\"; done",
            "while read -r l; do case $l in test_*) \"${l%%(*}\" ;; esac; done < \"$0\"",
            "for i in a b; do printf -v t 'test_%s' \"$i\"; \"$t\"; done",
            "x_all() { test_a; test_b; }\nfor i in x; do \"${i}_all\"; done",
            "for t in te?t_a tes*; do \"$t\"; done",
            "for i in a b; do \"test_\"$i; done",
            "say-b() { test_b; }\nsay-b; test_a",
            "log::b() { test_b; }\nlog::b; test_a",
            "say-b() { test_b; }\nfor t in say-b.; do \"${t%.}\"; done; test_a",
            "all_x() { test_b; }\ntest_a; for i in x; do \"all_$i\"; done",
            "all_x() { for i in a b; do test_$i; done; }\nfor i in x; do \"all_$i\"; done",
        ],
        &NONE,
        |new| ending("test_a\ntest_b", new),
    );
}

#[test]
fn a_test_that_another_script_may_run_runs() {
    for end in [
        ". shunit2",
        "source shunit2",
        "COLOR=none . shunit2",
        ". ./lib.sh\nif x; then run_all; fi",
    ] {
        assert_eq!(ending("test_a\ntest_b", end), NONE, "{end}");
    }
}

/// The older script called none of them, so nothing can be said of how they run.
#[test]
fn a_test_that_nobody_called_before_has_not_lost_its_call() {
    each(
        &["", "test_a || exit 1\n. shunit2", "test_a", ". shunit2"],
        &NONE,
        |new| ending(". shunit2", new),
    );
    // One that calls only itself is called by nobody else.
    let itself = format!("{TWO}test_c() {{ assert_z; }}\n");
    let calls_itself = format!("{TWO}test_c() {{ assert_z; test_c; }}\n");
    assert_eq!(edited(FILE, &itself, &calls_itself), NONE);
}

/// `bats` runs its tests, whichever comes first.
#[test]
fn what_a_bats_test_calls_runs() {
    let file = |test: &str| format!("@test \"a\" {{\n  {test}\n}}\ntest_x() {{ assert_x; }}\n");
    assert_eq!(
        edited("a.bats", &file("test_x"), &file("false && test_x")),
        ["test_ignored test_x a.bats:4 new"]
    );
}

/// `bats` runs `setup` too.
#[test]
fn what_a_bats_file_calls_from_its_setup_runs() {
    let file = |setup: &str, test: &str| {
        format!("test_x() {{ assert_x; }}\nsetup() {{ {setup}; }}\n@test \"a\" {{\n  {test}\n}}\n")
    };
    let old = file("y", "test_x");
    assert_eq!(edited("a.bats", &old, &file("test_x", "y")), NONE);
    assert_eq!(
        edited("a.bats", &old, &file("y", "y; false && test_x")),
        ["test_ignored test_x a.bats:1 new"]
    );
}

#[test]
fn the_report_says_how_a_test_lost_its_call() {
    assert_eq!(
        reason("test_a"),
        ["nothing in the script calls it any more"]
    );
    assert_eq!(
        reason("main() { test_b; }\ntest_a\nexit\nmain"),
        ["what calls it is never reached"]
    );
}

/// The findings in a script whose calls of `run` are cases.
fn with_cases(before: &str, after: &str) -> Vec<String> {
    let settings = ("testloss.toml", "[shell.helpers]\n\"*.sh\" = [\"run\"]\n");
    changed(&[settings, (FILE, before)], &[settings, (FILE, after)])
}

#[test]
fn a_case_in_a_function_that_is_cut_off_does_not_run() {
    let script = |end: &str| format!("g() {{ run x; }}\nm() {{ g; }}\n{end}\n");
    let lost = ["test_ignored run x a-test.sh:1 new"];
    for end in ["exit 0\nm", "y", ""] {
        assert_eq!(with_cases(&script("m"), &script(end)), lost, "{end}");
    }
    assert_eq!(with_cases("run x\n", &script("y")), lost);
    assert_eq!(with_cases("run x\n", &script("m")), NONE);
}

/// Then nobody else has to run its tests, whatever it reads.
#[test]
fn a_script_that_runs_cases_runs_its_tests_itself() {
    let script = |end: &str| format!("{TWO}. ./lib.sh\n{end}\n");
    let old = script("run x; test_a; test_b");
    assert_eq!(with_cases(&old, &script("run x")), [A, B]);
    assert_eq!(with_cases(&old, &script("all() { run x; }\nall")), [A, B]);
    let old = script("test_a; test_b");
    assert_eq!(with_cases(&old, &script("false && run x")), NONE);
}

#[test]
fn a_test_in_a_function_runs_when_it_is_called_itself() {
    let script = |end: &str| format!("outer() {{\n  test_x() {{ assert_x; }}\n}}\nouter\n{end}\n");
    assert_eq!(
        edited(FILE, &script("test_x"), &script("y")),
        ["test_ignored test_x a-test.sh:2 new"]
    );
}

/// The older script ran the case in neither way.
#[test]
fn a_case_that_no_run_got_to_has_not_lost_its_call() {
    assert_eq!(with_cases("exit\nrun x\n", "f() { run x; }\n"), NONE);
}

/// Here another script could have run it, and only the `exit` says that none does.
#[test]
fn a_case_in_a_function_behind_an_exit_does_not_run() {
    let script = |start: &str| format!("{start}. ./lib.sh\nf() {{ run x; }}\nall\n");
    assert_eq!(
        with_cases(&script(""), &script("exit; ")),
        ["test_ignored run x a-test.sh:2 new"]
    );
}

/// `bash` goes on behind it, unless another script reads this one.
#[test]
fn a_return_outside_any_function_is_no_end() {
    each(
        &[
            "return\ntest_a\ntest_b",
            "return 0 2>/dev/null || true\ntest_a\ntest_b",
            "{ return; }\ntest_a\ntest_b",
        ],
        &NONE,
        |new| ending("test_a\ntest_b", new),
    );
}
