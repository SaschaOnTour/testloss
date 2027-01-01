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

#[test]
fn a_case_that_a_constant_condition_keeps_out_does_not_run() {
    each(
        &[
            "false && run x",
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
        ],
        &OFF,
        after,
    );
}

#[test]
fn a_case_behind_a_condition_that_can_hold_runs() {
    each(
        &[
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
        ],
        &NONE,
        after,
    );
}

#[test]
fn a_case_behind_the_end_of_the_script_does_not_run() {
    each(
        &[
            "{ exit; }\nrun x",
            "{ y; { exit 1; }; }\nrun x",
            "true && exit\nrun x",
            "false || exit\nrun x",
            "exit || y\nrun x",
            "exit || run x",
            "if true; then exit; fi\nrun x",
            "if exit; then y; fi\nrun x",
            "! exit\nrun x",
        ],
        &OFF,
        after,
    );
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
