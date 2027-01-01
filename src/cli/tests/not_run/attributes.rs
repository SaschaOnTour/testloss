//! Attributes that hold only in some builds, or in none.

use super::{NONE, changed, each, edited};

const TEST: &str = "#[test]\nfn a() {\n    assert!(f());\n}\n";

fn after(new: &str) -> Vec<String> {
    edited("src/lib.rs", TEST, new)
}

fn test(body: &str) -> String {
    format!("#[test]\nfn a() {{\n{body}\n}}\n")
}

#[test]
fn an_ignore_within_more_than_one_condition_counts() {
    each(
        &[
            "cfg_attr(test, ignore)",
            "cfg_attr(test, cfg_attr(test, ignore))",
            "cfg_attr(unix, allow(x), cfg_attr(test, ignore = \"slow\"))",
            "cfg_attr(test, cfg(any()))",
        ],
        &["test_ignored a src/lib.rs:3 new"],
        |attribute| after(&format!("#[{attribute}]\n{TEST}")),
    );
}

#[test]
fn an_attribute_under_a_condition_that_never_holds_says_nothing() {
    for attribute in [
        "cfg_attr(any(), ignore)",
        "cfg_attr(test, cfg_attr(false, ignore))",
        "cfg_attr(false, cfg_attr(test, ignore))",
        "cfg_attr(test, cfg(test))",
    ] {
        assert_eq!(after(&format!("#[{attribute}]\n{TEST}")), NONE);
    }
    let panics = format!("#[should_panic]\n{TEST}");
    let never = format!("#[cfg_attr(any(), should_panic)]\n{TEST}");
    let lost = ["should_panic_lost a src/lib.rs:3 new"];
    assert_eq!(edited("src/lib.rs", &panics, &never), lost);
    let cases = |second: &str| format!("#[rstest]\n#[case(1)]\n{second}\nfn a() {{}}\n");
    let never = cases("#[cfg_attr(any(), case(2))]");
    assert_eq!(edited("src/lib.rs", &cases("#[case(2)]"), &never).len(), 1);
}

#[test]
fn a_test_attribute_makes_a_test_only_where_it_holds() {
    let set = |attributes: &str| after(&TEST.replace("#[test]", attributes));
    let lost = ["test_attribute_lost a src/lib.rs:2 new"];
    assert_eq!(set("#[cfg_attr(any(), test)]"), lost);
    assert_eq!(set("#[cfg_attr(not(test), test)]"), lost);
    let ignored = ["test_ignored a src/lib.rs:2 new"];
    assert_eq!(set("#[cfg_attr(unix, test)]"), ignored);
    assert_eq!(set("#[cfg_attr(test, test)]"), NONE);
    assert_eq!(set("#[cfg_attr(unix, test)] #[test]"), NONE);
    // One for each kind of build.
    let each = "#[cfg_attr(unix, tokio::test)] #[cfg_attr(not(unix), test)]";
    assert_eq!(set(each), NONE);
    let never = "#[cfg_attr(unix, tokio::test)] #[cfg_attr(any(), test)]";
    assert_eq!(set(never), ignored);
}

#[test]
fn an_assertion_that_is_never_built_checks_nothing() {
    each(
        &[
            "#[cfg(any())] assert!(f());",
            "#[cfg(any())] { assert!(f()); }",
            "#[cfg(any())] let x = g(1, assert!(f()));",
            "#[cfg(any())] if x { assert!(f()) } else { assert!(f()) }",
            "#[allow(x)] #[cfg(false)] assert!(f());",
        ],
        &["fewer_assertions a src/lib.rs:2 new 1->0 assertions"],
        |body| after(&test(body)),
    );
}

#[test]
fn a_condition_ends_with_its_statement() {
    each(
        &[
            "#[cfg(any())] g(); assert!(f());",
            "#[cfg(any())] use a::{b, c}; assert!(f());",
            "#[cfg(any())] { g() } assert!(f());",
            "#[cfg(any())] if x { g() } else { h() } assert!(f());",
            "#[cfg(any())] vec! {1} assert!(f());",
            "#[cfg(any())] fn b() {} assert!(f());",
            "#[cfg(test)] assert!(f());",
            "#[cfg(unix)] assert!(f());",
        ],
        &NONE,
        |body| after(&test(body)),
    );
}

#[test]
fn a_condition_counts_for_a_macro_and_what_stands_in_it() {
    let suite = |attribute: &str| format!("{attribute} proptest! {{ {TEST} }}\n");
    let off = ["test_ignored a src/lib.rs:2 new"];
    let edited = |new| edited("src/lib.rs", &suite(""), &suite(new));
    assert_eq!(edited("#[cfg(any())]"), off);
    assert_eq!(edited("#[cfg(unix)]"), off);
    let files = |root| {
        [
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/lib.rs", root),
            ("src/t.rs", TEST),
        ]
    };
    let plain = files("include!(\"t.rs\");");
    let never = files("#[cfg(any())] include!(\"t.rs\");");
    assert_eq!(changed(&plain, &never), ["test_ignored a src/t.rs:2 new"]);
}

#[test]
fn what_is_only_quoted_is_no_code() {
    let quoted = after(&test("let _ = stringify!(assert!(f()));"));
    let fewer = ["fewer_assertions a src/lib.rs:2 new 1->0 assertions"];
    assert_eq!(quoted, fewer);
}

#[test]
fn a_block_that_returns_ends_what_stands_around_it() {
    let fewer = ["fewer_assertions a src/lib.rs:2 new 1->0 assertions"];
    each(
        &[
            "{ return; } assert!(f());",
            "g(); { g(); { return } } assert!(f());",
        ],
        &fewer,
        |body| after(&test(body)),
    );
    each(
        &[
            "if x { return; } assert!(f());",
            "if x { g() } else { return; } assert!(f());",
            "let h = || { return; }; assert!(f());",
            "{ if x { return; } } assert!(f());",
            "{ return assert!(f()); }",
        ],
        &NONE,
        |body| after(&test(body)),
    );
}

#[test]
fn constants_in_brackets_or_compared_with_false_check_nothing() {
    each(
        &[
            "assert!((true));",
            "assert!(false == false);",
            "assert!((1, 2) == (1, 2));",
            "assert_eq!([false], [false]);",
        ],
        &["fewer_assertions a src/lib.rs:2 new 1->0 assertions"],
        |assertion| after(&test(assertion)),
    );
    // Each of them fails wherever it is reached.
    each(&["assert!((false));", "assert!(false);"], &NONE, |a| {
        after(&test(a))
    });
}

#[test]
fn an_argument_of_the_message_is_not_compared() {
    let value = test("assert_eq!(x, 1, \"{}\", true);");
    let condition = test("assert!(x > 0, \"{}\", true);");
    assert_eq!(
        edited("src/lib.rs", &value, &condition),
        ["weaker_assertions a src/lib.rs:2 new 1->0 comparisons"]
    );
}

/// Whether a test has to panic matters in the runs that it has.
#[test]
fn a_test_that_has_to_panic_in_fewer_of_its_runs_lost_that() {
    let panics = |around: &str, when: &str| {
        edited(
            "src/lib.rs",
            &format!("{around}#[should_panic]\n{TEST}"),
            &format!("{around}#[cfg_attr({when}, should_panic)]\n{TEST}"),
        )
    };
    let lost = ["should_panic_lost a src/lib.rs:3 new"];
    assert_eq!(panics("", "unix"), lost);
    assert_eq!(panics("#[cfg(unix)] ", "not(unix)"), lost);
    assert_eq!(panics("#[cfg(unix)] ", "unix"), NONE);
    assert_eq!(panics("", "test"), NONE);
    let ignored = format!("#[ignore]\n{TEST}");
    assert_eq!(edited("src/lib.rs", &ignored, TEST), NONE);
}
