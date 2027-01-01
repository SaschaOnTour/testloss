//! Cases taken out of a test: rows of a table in its body, and `#[case]` above it.

use super::support::Repo;

/// The findings if the body of one test changes.
fn edited(before: &str, after: &str) -> Vec<String> {
    let file = |body: &str| format!("#[test]\nfn a() {{\n    {body}\n}}\n");
    let (before, after) = (file(before), file(after));
    Repo::changed(&[("src/lib.rs", &before)], &[("src/lib.rs", &after)]).findings()
}

const NONE: [&str; 0] = [];

fn fewer(counts: &str) -> [String; 1] {
    [format!("fewer_cases a src/lib.rs:2 new {counts} cases")]
}

#[test]
fn a_row_taken_out_of_a_table_is_reported() {
    let body = |rows: &str| format!("for (x, y) in {rows} {{ assert_eq!(f(x), y); }}");
    for (before, after) in [
        ("[(1, 2), (3, 4), (5, 6)]", "[(1, 2), (5, 6)]"),
        ("vec![(1, 2), (3, 4), (5, 6)]", "vec![(1, 2), (5, 6)]"),
        (
            "&[(1, 2), (3, 4), (5, 6)]",
            "&[(1, 2),\n (5, 6), // why\n ]",
        ),
        // One was changed beside it, and one stands there twice.
        ("[(1, 2), (3, 4), (5, 6)]", "[(1, 2), (5, 7)]"),
        ("[(1, 2), (1, 2), (3, 4)]", "[(1, 2), (3, 4)]"),
    ] {
        assert_eq!(
            edited(&body(before), &body(after)),
            fewer("3->2"),
            "{after}"
        );
    }
}

#[test]
fn a_table_that_lost_no_row_is_none_that_got_shorter() {
    for (before, after) in [
        ("f([1, 2]);", "f([1, 2]); g();"),
        ("f(1, 2, 3);", "f(1, 2);"),
        ("f([1, 2]);", "f([1, 2, 3]);"),
        ("f([1, 2]);", "f([2, 1]);"),
        ("f([1, 2]);", "f([1, 3]);"),
        ("f([1, 2]); g([3, 4]);", "g([3, 4]); f([1, 2]);"),
        ("f([1, 2, 3]);", "f(vec![\n 1,\n 2, // two\n 3,\n ]);"),
    ] {
        assert_eq!(edited(before, after), NONE, "{before} {after}");
    }
}

/// Which table it was cannot be known then, and nearly all of these were found to be no loss.
#[test]
fn a_table_of_which_no_row_is_left_is_not_reported() {
    assert_eq!(edited("f([1, 2, 3]);", "f([4, 5]);"), NONE);
    assert_eq!(edited("f([1, 2, 3]);", "f(all());"), NONE);
}

#[test]
fn a_table_is_held_against_the_one_that_shares_the_most_rows() {
    let before = "f([1, 2, 3, 4]); f([1, 7, 8, 9, 10]);";
    assert_eq!(
        edited(before, "f([1, 7, 8, 9, 11]); f([1, 2, 3]);"),
        fewer("4->3")
    );
    assert_eq!(edited(before, "f([1, 7, 8]); f([1, 2, 3]);"), fewer("9->6"));
}

/// The first table shares a row with both new ones and the second only with one, so no order in which
/// they stand may take that one away.
#[test]
fn a_table_that_could_be_two_others_leaves_each_its_own() {
    for before in ["f([1, 2]); f([2, 3, 4, 5]);", "f([2, 3, 4, 5]); f([1, 2]);"] {
        for after in ["f([1, 6]); f([2, 3, 4]);", "f([2, 3, 4]); f([1, 6]);"] {
            assert_eq!(edited(before, after), fewer("4->3"), "{before} {after}");
        }
    }
    assert_eq!(
        edited("f([1, 2, 3]); f([1, 4]);", "f([1, 2, 5]); f([1, 2, 3, 4]);"),
        NONE
    );
}

/// Either of the first two can be the first of the others, and the report has to say the same whichever
/// stands first.
#[test]
fn the_order_of_the_tables_decides_nothing() {
    let found = |before| edited(before, "f([1, 2]); f([1, 7, 8, 9, 0]);");
    let first = found("f([1, 2, 3]); f([1, 2, 4, 5]);");
    assert_eq!(first.len(), 1);
    assert_eq!(found("f([1, 2, 4, 5]); f([1, 2, 3]);"), first);
}

/// That is another expected value, and the README names it as a limit.
#[test]
fn a_shorter_list_within_an_assertion_is_no_shorter_table() {
    assert_eq!(
        edited("assert_eq!(f(), [1, 2, 3]);", "assert_eq!(f(), [1, 2]);"),
        NONE
    );
    assert_eq!(
        edited(
            "assert_eq!(f(), vec![g([1, 2])]);",
            "assert_eq!(f(), vec![g([1])]);"
        ),
        NONE
    );
}

#[test]
fn only_the_tables_of_tests_hold_cases() {
    let helper = |rows: &str| format!("fn check() {{ f({rows}); assert!(x); }}\n");
    let repo = Repo::changed(
        &[("src/lib.rs", &helper("[1, 2]"))],
        &[("src/lib.rs", &helper("[1]"))],
    );
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn fewer_case_attributes_are_reported() {
    let test = |cases: &str| format!("#[rstest]\n{cases}fn a(#[case] n: u8) {{ f(n); }}\n");
    let changed = |before: &str, after: &str| {
        Repo::changed(
            &[("src/lib.rs", &test(before))],
            &[("src/lib.rs", &test(after))],
        )
        .findings_without_lines()
    };
    let lost = ["fewer_cases a src/lib.rs new 2->1 cases"];
    assert_eq!(changed("#[case(1)]\n#[case(2)]\n", "#[case(1)]\n"), lost);
    let named = "#[case::one(1)]\n#[rstest::case::two(2)]\n";
    assert_eq!(changed(named, "#[case::one(1)]\n"), lost);
    assert_eq!(
        changed("#[case(1)]\n#[case(2)]\n", "#[case(1)]\n#[case(3)]\n"),
        NONE
    );
    assert_eq!(
        changed("#[case(1)]\n#[timeout(case)]\n", "#[case(1)]\n"),
        NONE
    );
}
