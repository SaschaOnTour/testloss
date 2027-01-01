//! Which commands a shell script gets to, as `bash` runs it.

use super::{NONE, changed, each};

const SETTINGS: (&str, &str) = ("testloss.toml", "[shell.helpers]\n\"a.sh\" = [\"run\"]\n");
const OFF: [&str; 1] = ["test_ignored run x"];

/// The findings if this script takes the place of one that only runs the case, without lines.
fn after(script: &str) -> Vec<String> {
    let findings = changed(
        &[SETTINGS, ("a.sh", "run x\n")],
        &[SETTINGS, ("a.sh", script)],
    );
    let named = findings.iter().filter_map(|f| f.split_once(" a.sh"));
    named.map(|(what, _)| what.to_owned()).collect()
}

/// What no run gets to, as constants say it.
const KEPT_OUT: &[&str] = &[
    "false && run x",
    "( false ) && run x",
    "( true ) || run x",
    "true || run x",
    ": || run x",
    "false && y && run x",
    "! true && run x",
    "if ! true; then run x; fi",
    "if y; false; then run x; fi",
    "if true; then y; else run x; fi",
    "if true; then y; elif y; then run x; fi",
    "if false && y; then run x; fi",
    "until true; do run x; done",
    "while ! :; do run x; done",
    "if exit 0; then run x; fi",
    "if exit 0; then y; else run x; fi",
    "if y; then z; elif exit; then y; else run x; fi; exit; run x",
    "if y && exit || exit; then z; fi; run x",
    "while exit; do run x; done",
    "until exit; do y; done; run x",
    "y && exit 0 || exit 0; run x",
    "y || exit 0 && exit 0; run x",
    "{ exit; } && run x",
    "! exit || run x",
    "while true; do exit; done; run x",
    "while true; do y; done; run x",
    "while true; do y && continue; done; run x",
    "while true; do for i in y; do break; done; done; run x",
    "while true; do for i in y; do break 1; done; done; run x",
    "while true; do while true; do break 2; done; run x; done",
    "until false; do y; done; run x",
    "for i in y; do break; run x; done",
    "for i in y; do continue; run x; done",
    "for ((;;)); do { break; }; run x; done",
    "while true; do (break); done; run x",
    "case y in z) exit ;; *) exit 1 ;; esac; run x",
    "if y; then false; else false; fi && run x",
    "{ y; false; } && run x",
];

#[test]
fn a_case_that_a_constant_condition_keeps_out_does_not_run() {
    each(KEPT_OUT, &OFF, after);
}

/// What some run gets to, or may get to.
const LET_IN: &[&str] = &[
    "true && run x",
    "false || run x",
    "false && y || run x",
    "y && run x",
    "y || run x",
    "! false && run x",
    "! y && run x",
    "if ! false; then run x; fi",
    "if ! y; then run x; fi",
    "if false; then y; else run x; fi",
    "if false || y; then run x; fi",
    "if y | false; then run x; fi",
    "if false; y; then run x; fi",
    "until false; do run x; done",
    "while true; do run x; done",
    "while true; do if y; then break; fi; done; run x",
    "while true; do while true; do break 2; done; done; run x",
    "while break; do y; done; run x",
    "continue; run x",
    "while true; do while true; do break $n; done; run x; done",
    "while true; do break 2; done; run x",
    "while true; do for i in y; do break $n; done; done; run x",
    "while true; do for i in y; do break 2; done; done; run x",
    "while true; do for i in y; do for j in y; do break 3; done; done; done; run x",
    "while true; do while break 2; do y; done; done; run x",
    "for i in y; do break 2; done; run x",
    "for i in y; do exit; done; run x",
    "for i in y; do (break); run x; done",
    "for i in y; do f() { break; run x; }; f; done",
    "break; run x",
    "case y in z) exit ;; esac; run x",
    "case y in z) exit ;; *) ;; esac; run x",
];

#[test]
fn a_case_behind_a_condition_that_can_hold_runs() {
    each(LET_IN, &NONE, after);
}

/// What stands behind a command that always ends the script.
const BEHIND_THE_END: &[&str] = &[
    "{ exit; }\nrun x",
    "{ y; { exit 1; }; }\nrun x",
    "true && exit\nrun x",
    "false || exit\nrun x",
    "exit || y\nrun x",
    "exit || run x",
    "if true; then exit; fi\nrun x",
    "if exit; then y; fi\nrun x",
    "! exit\nrun x",
];

#[test]
fn a_case_behind_the_end_of_the_script_does_not_run() {
    each(BEHIND_THE_END, &OFF, after);
    each(
        &[
            "exit &\nrun x",
            "{ exit; } &\nrun x",
            "{ exit; } | y\nrun x",
            "( exit )\nrun x",
            "( { exit; } )\nrun x",
            "false && exit\nrun x",
            "true || exit\nrun x",
            "{ y || exit; }\nrun x",
            "if y; then exit; fi\nrun x",
            "while y; do exit; done\nrun x",
        ],
        &NONE,
        after,
    );
}

#[test]
fn a_case_in_a_function_runs_only_where_the_function_does() {
    each(
        &[
            "exit\nf() { run x; }",
            "f() { run x; }\nexit\nf",
            "if false; then f() { run x; }; fi",
            "exit\nf() { g() { run x; }; }",
        ],
        &OFF,
        after,
    );
    each(
        &[
            "f() { run x; }\nf\nexit",
            "f() { run x; }\ng() { f; }\ng\nexit\nf",
            ". ./lib.sh\nf() { run x; }\nall\nexit",
        ],
        &NONE,
        after,
    );
}

#[test]
fn a_case_behind_an_if_that_always_ends_the_script_does_not_run() {
    each(
        &[
            "if y; then exit; else exit 1; fi\nrun x",
            "if y; then exit; elif z; then exit; else exit; fi\nrun x",
            "if true; then exit; fi\nrun x",
            "exec true\nrun x",
            "exec -a name true\nrun x",
        ],
        &OFF,
        after,
    );
}

#[test]
fn a_case_behind_an_if_that_may_go_on_runs() {
    each(
        &[
            "if y; then exit; fi\nrun x",
            "if y; then exit; else z; fi\nrun x",
            "if y; then exit; elif z; then exit; fi\nrun x",
            "( if y; then exit; else exit; fi )\nrun x",
            "( exec true )\nrun x",
            "exec 2>/dev/null\nrun x",
            "exec {log}>/dev/null\nrun x",
        ],
        &NONE,
        after,
    );
}
