//! The cases the build order names, each against a real repository.

use crate::support::Repo;

const NONE: [&str; 0] = [];

const EMPTY_TEST: &str = "#[test]
fn rejects_empty() {
    assert_eq!(parse(\"\"), None);
}
";

const UNRELATED: (&str, &str) = (
    "crates/b/src/lib.rs",
    "#[test]\nfn adds() {\n    assert_eq!(add(1, 2), 3);\n}\n",
);

/// Deletes the test `gone` holds and adds an unrelated one in another crate.
fn deleted(gone: &str) -> Vec<String> {
    let kept = "fn parse() {}\n";
    Repo::changed(
        &[("crates/a/src/lib.rs", &format!("{kept}{gone}"))],
        &[("crates/a/src/lib.rs", kept), UNRELATED],
    )
    .findings()
}

/// Changes the one file of a repository.
fn edited(before: &str, after: &str) -> Vec<String> {
    Repo::changed(&[("src/lib.rs", before)], &[("src/lib.rs", after)]).findings()
}

#[test]
fn a_deleted_test_is_not_offset_by_an_unrelated_new_one() {
    assert_eq!(
        deleted(EMPTY_TEST),
        ["test_vanished rejects_empty crates/a/src/lib.rs:3 old 1->0 tests"]
    );
}

#[test]
fn a_deleted_should_panic_test_has_vanished() {
    assert_eq!(
        deleted("#[test]\n#[should_panic]\nfn overflows() {\n    parse();\n}\n"),
        ["test_vanished overflows crates/a/src/lib.rs:4 old 1->0 tests"]
    );
}

#[test]
fn a_deleted_test_that_asserts_in_a_helper_has_vanished() {
    let helper = "fn check(n: u32) {\n    assert!(n > 0);\n}\n";
    let test = "#[test]\nfn is_positive() {\n    check(1);\n}\n";
    let repo = Repo::changed(
        &[("crates/a/src/lib.rs", &format!("{helper}{test}"))],
        &[("crates/a/src/lib.rs", helper), UNRELATED],
    );
    assert_eq!(
        repo.findings(),
        ["test_vanished is_positive crates/a/src/lib.rs:5 old 1->0 tests"]
    );
}

#[test]
fn a_deleted_snapshot_test_has_vanished() {
    assert_eq!(
        deleted("#[test]\nfn renders() {\n    insta::assert_snapshot!(render());\n}\n"),
        ["test_vanished renders crates/a/src/lib.rs:3 old 1->0 tests"]
    );
}

#[test]
fn a_test_moved_to_another_file_is_no_loss() {
    let repo = Repo::changed(
        &[("crates/a/src/lib.rs", EMPTY_TEST)],
        &[("crates/b/tests/parsing.rs", EMPTY_TEST)],
    );
    assert_eq!(repo.findings(), NONE);
    assert_eq!(repo.renames(), NONE);
}

#[test]
fn a_file_split_into_three_is_no_loss() {
    let [one, two, three] = ["one", "two", "three"]
        .map(|name| format!("#[test]\nfn {name}() {{\n    assert_eq!({name}(), 1);\n}}\n"));
    let repo = Repo::changed(
        &[("tests/all.rs", &format!("{one}{two}{three}"))],
        &[
            ("tests/one.rs", &one),
            ("tests/two.rs", &two),
            ("tests/three.rs", &three),
        ],
    );
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn a_new_name_with_the_same_assertions_is_a_rename() {
    let repo = Repo::changed(
        &[("src/lib.rs", EMPTY_TEST)],
        &[(
            "src/lib.rs",
            &EMPTY_TEST.replace("rejects_empty", "empty_is_none"),
        )],
    );
    assert_eq!(repo.findings(), NONE);
    assert_eq!(
        repo.renames(),
        ["rejects_empty src/lib.rs:2 -> empty_is_none src/lib.rs:2"]
    );
}

#[test]
fn one_of_two_tests_of_a_name_is_deleted() {
    let test = |n: u32| format!("#[test]\nfn works() {{\n    assert_eq!(run(), {n});\n}}\n");
    let repo = Repo::changed(
        &[
            ("crates/a/src/lib.rs", &test(1)),
            ("crates/b/src/lib.rs", &test(2)),
        ],
        &[("crates/b/src/lib.rs", &test(2))],
    );
    assert_eq!(
        repo.findings(),
        ["test_vanished works crates/a/src/lib.rs:2 old 2->1 tests"]
    );
}

#[test]
fn a_comparison_that_became_a_condition_is_weaker() {
    assert_eq!(
        edited(
            "#[test]\nfn runs() {\n    assert_eq!(runs.len(), 2);\n}\n",
            "#[test]\nfn runs() {\n    assert!(runs.len() >= 2);\n}\n",
        ),
        ["weaker_assertions runs src/lib.rs:2 new 1->0 comparisons"]
    );
}

#[test]
fn a_call_inside_an_assertion_may_gain_an_argument() {
    assert_eq!(
        edited(
            "#[test]\nfn runs() {\n    assert_eq!(run(1), 2);\n}\n",
            "#[test]\nfn runs() {\n    assert_eq!(run(1, None), 2);\n}\n",
        ),
        NONE
    );
}

#[test]
fn a_new_helper_beside_a_changed_assertion_is_no_loss() {
    assert_eq!(
        edited(
            "#[test]\nfn runs() {\n    assert_eq!(run(1), 2);\n}\n",
            "fn check(n: u32) {\n    assert!(n > 0);\n}\n\
             #[test]\nfn runs() {\n    assert_eq!(run(2), 3);\n}\n",
        ),
        NONE
    );
}

#[test]
fn three_assertions_that_became_one_are_fewer() {
    assert_eq!(
        edited(
            "#[test]\nfn runs() {\n    assert!(a);\n    assert!(b);\n    assert!(c);\n}\n",
            "#[test]\nfn runs() {\n    assert!(a);\n}\n",
        ),
        ["fewer_assertions runs src/lib.rs:2 new 3->1 assertions"]
    );
}

#[test]
fn assertions_moved_into_a_helper_are_reported_with_the_helper() {
    let repo = Repo::changed(
        &[(
            "src/lib.rs",
            "#[test]\nfn runs() {\n    assert_eq!(a, 1);\n    assert_eq!(b, 2);\n}\n",
        )],
        &[(
            "src/lib.rs",
            "fn check(a: u8, b: u8) {\n    assert_eq!(a, 1);\n    assert_eq!(b, 2);\n}\n\
             #[test]\nfn runs() {\n    check(a, b);\n}\n",
        )],
    );
    assert_eq!(
        repo.findings(),
        ["fewer_assertions runs src/lib.rs:6 new 2->0 assertions"]
    );
    let text = repo.run(&["--base", "HEAD"]).stdout;
    assert!(
        text.contains("now calls check, which holds 2 assertions (src/lib.rs:1)"),
        "{text}"
    );
}

#[test]
fn an_ignored_test_is_switched_off() {
    let ignored =
        "#[test]\n#[ignore]\nfn rejects_empty() {\n    assert_eq!(parse(\"\"), None);\n}\n";
    assert_eq!(
        edited(EMPTY_TEST, ignored),
        ["test_ignored rejects_empty src/lib.rs:3 new"]
    );
}

#[test]
fn a_test_ignored_through_cfg_attr_is_switched_off() {
    let ignored = "#[test]\n#[cfg_attr(not(windows), ignore = \"slow\")]\nfn rejects_empty() {\n    assert_eq!(parse(\"\"), None);\n}\n";
    assert_eq!(
        edited(EMPTY_TEST, ignored),
        ["test_ignored rejects_empty src/lib.rs:3 new"]
    );
}

#[test]
fn a_function_that_lost_its_test_attribute_is_switched_off() {
    assert_eq!(
        edited(EMPTY_TEST, &EMPTY_TEST.replace("#[test]\n", "")),
        ["test_attribute_lost rejects_empty src/lib.rs:1 new"]
    );
}

#[test]
fn text_that_looks_like_a_test_is_not_code() {
    let quoted = "const A: &str = \"#[test] fn in_string() { assert!(true); }\";
const B: &str = r#\"
#[test]
fn in_raw_string() { assert!(\"}\"); }
\"#;
// #[test] fn in_comment() { assert!(true); }
/* #[test] fn in_block_comment() { { { assert!(true); } */
";
    assert_eq!(edited(&format!("{quoted}{EMPTY_TEST}"), EMPTY_TEST), NONE);
}

#[test]
fn a_file_that_does_not_parse_is_an_error_that_names_it() {
    let repo = Repo::changed(
        &[("src/lib.rs", EMPTY_TEST)],
        &[
            ("src/lib.rs", EMPTY_TEST),
            ("src/broken.rs", "fn broken( {\n"),
        ],
    );
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!((run.code, run.stdout.as_str()), (2, ""));
    assert!(run.stderr.contains("src/broken.rs:1"), "{}", run.stderr);
}
