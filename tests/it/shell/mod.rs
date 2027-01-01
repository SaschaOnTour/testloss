//! Tests written in shell.

mod bats;
mod substitutions;

use crate::support::Repo;

const NONE: [&str; 0] = [];
const SETTINGS: (&str, &str) = (
    "testloss.toml",
    "[shell.helpers]\n\"*-tests.sh\" = [\"run\"]\n\"deep/**\" = [\"expect_block\", \"run\"]\n",
);

/// Changes the files of a repository whose helper `run` is configured.
fn changed(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<String> {
    let with = |files: &[(&'static str, &'static str)]| files.to_vec();
    let settings = with(&[SETTINGS]);
    Repo::changed(&[&settings, before].concat(), &[&settings, after].concat()).findings()
}

fn edited(before: &str, after: &str) -> Vec<String> {
    changed(&[("a-tests.sh", before)], &[("a-tests.sh", after)])
}

#[test]
fn a_deleted_call_is_not_offset_by_a_new_one() {
    assert_eq!(
        edited("run clean \"x\"\n", "run clean \"y\"\n"),
        ["test_vanished run clean \"x\" a-tests.sh:1 old 1->0 tests"]
    );
}

#[test]
fn one_of_two_calls_on_a_line_is_deleted() {
    assert_eq!(
        edited("run a \"x\"; run b \"y\"\n", "run a \"x\"\n"),
        ["test_vanished run b \"y\" a-tests.sh:1 old 1->0 tests"]
    );
}

#[test]
fn a_call_over_several_lines_stands_at_its_first() {
    assert_eq!(
        edited("true\nrun a \"x\ny\nz\"\n", "true\n"),
        ["test_vanished run a \"x\ny\nz\" a-tests.sh:2 old 1->0 tests"]
    );
}

#[test]
fn a_call_moved_to_another_configured_file_is_no_loss() {
    assert_eq!(
        changed(
            &[("a-tests.sh", "run a \"x\"\n")],
            &[("deep/b.sh", "if true; then run a \"x\"; fi\n")]
        ),
        NONE
    );
}

#[test]
fn one_of_two_equal_calls_is_deleted() {
    assert_eq!(
        edited("run a \"x\"\nrun a \"x\"\n", "run a \"x\"\n"),
        ["test_vanished run a \"x\" a-tests.sh:2 old 2->1 tests"]
    );
}

#[test]
fn blanks_between_arguments_decide_nothing_and_blanks_in_quotes_do() {
    assert_eq!(
        edited("run a \"x\"\n", "  run   a \\\n    \"x\"  # why\n"),
        NONE
    );
    assert_eq!(edited("run a \"x y\"\n", "run a \"x  y\"\n").len(), 1);
}

#[test]
fn another_expected_result_is_reported_with_the_call_it_became() {
    let repo = |after: &str| {
        let before = "run clean \"x\"\nrun clean \"other\"\n";
        Repo::changed(
            &[SETTINGS, ("a-tests.sh", before)],
            &[SETTINGS, ("a-tests.sh", after)],
        )
    };
    let hint = "perhaps changed into: run growth \"x\" (a-tests.sh:1)";
    let shown = repo("run growth \"x\"\nrun clean \"other\"\n");
    assert_eq!(
        shown.findings(),
        ["test_vanished run clean \"x\" a-tests.sh:1 old 1->0 tests"]
    );
    let text = shown.run(&["--base", "HEAD"]).stdout;
    assert!(text.contains(hint), "{text}");
    // Only `clean` is shared, and that says nothing: another call has it too.
    let said = |before: &str, after: &str| {
        let (before, after) = (("a-tests.sh", before), ("a-tests.sh", after));
        let repo = Repo::changed(&[before, SETTINGS], &[after, SETTINGS]);
        repo.run(&["--base", "HEAD"]).stdout
    };
    for (before, after) in [
        ("run clean x\nrun clean z\n", "run clean y\nrun clean z\n"),
        ("run clean x\nrun clean z\n", "run clean y\n"),
        ("run x\n", "run y\n"),
    ] {
        let text = said(before, after);
        assert!(!text.contains("perhaps"), "{text}");
    }
    assert!(said("run x a\n", "run x b\n").contains("perhaps changed into: run x b"));
}

#[test]
fn a_call_that_was_commented_out_has_vanished() {
    assert_eq!(edited("run a \"x\"\n", "# run a \"x\"\n").len(), 1);
}

#[test]
fn calls_are_found_wherever_commands_stand() {
    let source = "f() { run 1; }
if run 2; then run 3; elif run 4; then run 5; else run 6; fi
while run 7; do run 8; done
until run 9; do run 10; done
for x in run no; do run 11; done
for ((i = 0; i < 1; i++)); do run 12; done
case run in run) run 13 ;; *) run 14 ;; esac
( run 15 ) && { run 16; } || ! run 17 | run 18 &
A=1 run 19 >/dev/null 2>&1
time run 20
[[ run == run ]] && run 21
coproc { run 22; }
coproc run 23
";
    let expected: Vec<_> = (1..=23).map(|n| format!("run {n}")).collect();
    let mut found: Vec<_> = edited(source, "true\n")
        .iter()
        .map(|finding| {
            finding
                .split(' ')
                .skip(1)
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    found.sort_by_key(|name| name[4..].parse::<usize>().unwrap());
    assert_eq!(found, expected);
}

#[test]
fn the_name_of_a_helper_in_a_text_is_no_call() {
    let texts = "echo \"
run a 'x'
\"
echo $'run b\\nrun c' run d
cat <<EOF
run e
EOF
# run f
x='run g'
";
    assert_eq!(edited(texts, "true\n"), NONE);
}

#[test]
fn a_call_nobody_configured_is_no_test() {
    assert_eq!(edited("check a \"x\"\n", "true\n"), NONE);
    // `expect_block` means something in `deep` only.
    assert_eq!(edited("expect_block a\n", "true\n"), NONE);
    assert_eq!(changed(&[("deep/a.sh", "expect_block a\n")], &[]).len(), 1);
}

#[test]
fn functions_named_as_tests_are_tests() {
    let source = "test_a() {\n    assertEquals 1 \"$x\"\n    assert_file b\n}\nfunction test_b { true; }\nhelper() { true; }\n";
    let calls = |source: &str| edited(source, "true\n");
    assert_eq!(
        calls(source),
        [
            "test_vanished test_a a-tests.sh:1 old 1->0 tests",
            "test_vanished test_b a-tests.sh:5 old 1->0 tests"
        ]
    );
    assert_eq!(
        edited(source, &source.replace("    assert_file b\n", "")),
        ["fewer_assertions test_a a-tests.sh:1 new 2->1 assertions"]
    );
    let renamed = source.replace("test_a", "test_c");
    assert_eq!(edited(source, &renamed), NONE);
}

#[test]
fn only_files_that_match_a_pattern_hold_tests() {
    let source = "test_a() { true; }\n";
    let vanished = |file: &str| Repo::changed(&[(file, source)], &[]).findings().len();
    for file in [
        "a.bats",
        "x/a-test.sh",
        "a-tests.sh",
        "a_test.sh",
        "a_tests.sh",
    ] {
        assert_eq!(vanished(file), 1, "{file}");
    }
    assert_eq!(vanished("test.sh"), 0);
    let settings = ("testloss.toml", "[shell]\nfiles = [\"checks/*\"]\n");
    let repo = Repo::changed(&[settings, ("checks/a", source)], &[settings]);
    assert_eq!(repo.findings().len(), 1);
}

/// What the program says to a file it cannot read.
fn refused(file: &str, source: impl AsRef<[u8]>) -> String {
    let repo = Repo::new(&[]);
    repo.write(file, source);
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!((run.code, run.stdout.as_str()), (2, ""));
    run.stderr
}

#[test]
fn a_file_that_does_not_parse_is_an_error_that_names_it() {
    let wrong = "the shell syntax is wrong";
    for (file, source, place, cause) in [
        ("a-test.sh", &b"true\nif x; then\n"[..], "3:1", wrong),
        ("a-test.sh", b"true\nif x; then", "2:11", wrong),
        ("a-test.sh", b"true\n  ;; x\n", "2:3", wrong),
        (
            "a-test.sh",
            b"true\nx 'y\n",
            "3:1",
            "unterminated single quote",
        ),
        (
            "a-test.sh",
            b"true\n# \xc3\xa4\xff\n",
            "2:4",
            "invalid utf-8",
        ),
        (
            "a-test.sh",
            b"x=$(case y in a) ;; esac)\n",
            "1:18",
            "the shell syntax is wrong; or this is a `case` within",
        ),
        ("a.bats", b"@test \"a\" {\n  (\n}\n", "3:2", wrong),
    ] {
        let said = refused(file, source);
        assert!(said.contains(&format!("{file}:{place}: {cause}")), "{said}");
    }
}

#[test]
fn a_case_in_a_substitution_is_read_when_its_patterns_are_closed() {
    let source = "x=$(case y in (a) z ;; esac)\nrun a\n";
    assert_eq!(edited(source, "true\n").len(), 1);
}

#[test]
fn parentheses_and_cases_can_stand_sixteen_deep() {
    let nested = |open: &str, close: &str, depth: usize| {
        open.repeat(depth) + "run a" + &close.repeat(depth) + "\n"
    };
    for (open, close, column) in [
        ("( ", " )", 33),
        ("case x in y) ", " ;; esac", 209),
        ("case x in (y) ", " ;; esac", 221),
    ] {
        let beside = nested(open, close, 1).repeat(20) + &"echo case in; echo case x\n".repeat(20);
        let fine = nested(open, close, 15) + &beside;
        assert_eq!(edited(&fine, &fine), NONE);
        assert_eq!(edited(&fine, "true\n").len(), 21);
        let said = refused("a-tests.sh", nested(open, close, 17));
        let wanted = format!("a-tests.sh:1:{column}: parentheses or `case` stand too deep");
        assert!(said.contains(&wanted), "{said}");
    }
    let sixteen = nested("( ", " )", 16);
    assert_eq!(edited(&sixteen, &sixteen), NONE);
    assert!(refused("a-tests.sh", "( a; ".repeat(17)).contains("too deep"));
    // Never closed, and still an answer.
    assert!(refused("a-tests.sh", "( ".repeat(40)).contains("too deep"));
}

#[test]
fn assertions_that_moved_into_a_helper_are_reported_with_it() {
    let old = "test_a() { assert_x; assert_y; }\n";
    let new = "test_a() { assert_x; check; }\ncheck() { assert_y; }\n";
    let repo = Repo::changed(&[("a-test.sh", old)], &[("a-test.sh", new)]);
    let text = repo.run(&["--base", "HEAD"]).stdout;
    let hint = "now calls check, which holds 1 assertion (a-test.sh:2)";
    assert!(text.contains(hint), "{text}");
}

#[test]
fn a_configured_name_asserts() {
    let settings = ("testloss.toml", "assertions = [\"expect\"]\n");
    let source = "check() { expect a; other; other; }\n";
    assert_eq!(
        Repo::changed(&[settings, ("a-test.sh", source)], &[settings]).findings(),
        ["helper_vanished check a-test.sh:1 old 1->0 assertions"]
    );
}

#[test]
fn a_name_that_fits_nothing_is_pointed_out() {
    let settings = "[python]\nfiles = [\"cheks/*.py\"]\n[shell]\nfiles = [\"b/*.sh\"]\n[shell.helpers]\n\"a/*.sh\" = [\"run\", \"rnu\"]\n";
    let repo = Repo::changed(
        &[
            ("testloss.toml", settings),
            ("a/a.sh", "run x\n"),
            ("b/b.sh", "rnu x\n"),
        ],
        &[("testloss.toml", settings), ("a/a.sh", "run x\n")],
    );
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
    let notes: Vec<_> = run
        .stdout
        .lines()
        .filter(|line| line.starts_with("note"))
        .collect();
    assert_eq!(
        notes,
        [
            "note: the configured pattern cheks/*.py matches no file in either tree",
            "note: the configured helper rnu is called nowhere in a/*.sh in either tree"
        ]
    );
}
