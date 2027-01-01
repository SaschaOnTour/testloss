//! Conditions of a build that only together say whether something is there (INV-13).

use super::{NONE, each, edited};

const TEST: &str = "#[test]\nfn a() {\n    assert!(f());\n}\n";
const NONE_LEFT: [&str; 1] = ["fewer_assertions a src/lib.rs:2 new 1->0 assertions"];
const OFF: [&str; 1] = ["test_ignored a src/lib.rs:2 new"];

fn with_body(body: &str) -> Vec<String> {
    let new = format!("#[test]\nfn a() {{\n{body}\n}}\n");
    edited("src/lib.rs", TEST, &new)
}

/// The findings if the test stands `within` something, where a `*` stands for it.
fn within(frame: &str) -> Vec<String> {
    edited("src/lib.rs", TEST, &frame.replace('*', TEST))
}

#[test]
fn an_attribute_counts_at_a_macro_however_it_is_called() {
    each(
        &[
            "#[cfg_attr(test, cfg(any()))] std::assert!(f());",
            "#[cfg_attr(test, cfg(any()))] assert!(f());",
            "#[cfg(any())] ::std::assert!(f());",
            "#[cfg_attr(test, cfg_attr(test, cfg(any())))] core::assert!(f());",
        ],
        &NONE_LEFT,
        with_body,
    );
    each(
        &[
            "#[cfg_attr(any(), cfg(any()))] std::assert!(f());",
            "#[cfg_attr(test, cfg(test))] std::assert!(f());",
            "std::assert!(f());",
            "core::assert!(f());",
            "return ::core::assert!(f());",
        ],
        &NONE,
        with_body,
    );
}

/// A renamed test is found by what it asserts, and that is the same.
#[test]
fn a_macro_of_the_standard_library_is_the_same_by_each_of_its_names() {
    let renamed = |assertion: &str| {
        let new = format!("#[test]\nfn b() {{\n{assertion}\n}}\n");
        edited("src/lib.rs", TEST, &new)
    };
    each(
        &[
            "std::assert!(f());",
            "core::assert!(f());",
            "::core::assert!(f());",
            "return ::std::assert!(f());",
        ],
        &NONE,
        renamed,
    );
    each(
        &[
            "own::assert!(f());",
            "crate::assert!(f());",
            "std::own::assert!(f());",
        ],
        &["test_vanished a src/lib.rs:2 old 1->0 tests"],
        renamed,
    );
}

#[test]
fn conditions_that_never_hold_together_leave_nothing() {
    each(
        &[
            "#[cfg(unix)] { #[cfg(not(unix))] assert!(f()); }",
            "#[cfg(all(unix, not(unix)))] assert!(f());",
            "#[cfg(unix)] #[cfg(not(unix))] assert!(f());",
            "#[cfg(not(any(unix, not(unix))))] assert!(f());",
            "#[cfg(feature = \"x\")] { #[cfg(not(feature=\"x\"))] assert!(f()); }",
        ],
        &NONE_LEFT,
        with_body,
    );
    each(
        &[
            "#[cfg(unix)] { #[cfg(not(windows))] assert!(f()); }",
            "#[cfg(feature = \"x\")] { #[cfg(not(feature = \"y\"))] assert!(f()); }",
            "#[cfg(any(unix, not(unix)))] assert!(f());",
        ],
        &NONE,
        with_body,
    );
}

#[test]
fn a_test_is_there_in_every_build_if_its_conditions_say_so_together() {
    each(
        &[
            "#[cfg(any(unix, not(unix)))]\nmod m {\n*}\n",
            "#[cfg(not(all(unix, not(unix))))]\nmod m {\n*}\n",
        ],
        &NONE,
        |frame| ignored_only(&within(frame)),
    );
    each(
        &[
            "#[cfg(unix)]\nmod m { #[cfg(not(unix))]\nmod n {\n*} }\n",
            "#[cfg(unix)]\nmod m {\n*}\n",
        ],
        &["test_ignored"],
        |frame| ignored_only(&within(frame)),
    );
}

/// What kind of finding each is, without the place.
fn ignored_only(findings: &[String]) -> Vec<String> {
    let kinds = findings
        .iter()
        .filter_map(|finding| finding.split(' ').next());
    kinds.map(str::to_owned).collect()
}

/// A condition around the test counts for what stands in it too.
#[test]
fn an_assertion_that_the_condition_around_its_test_rules_out_is_never_built() {
    let test = |assertion: &str| {
        format!("#[cfg(unix)]\nmod m {{\n#[test]\nfn a() {{ assert!(x); {assertion} }}\n}}\n")
    };
    let after = |assertion: &str| {
        ignored_only(&edited(
            "src/lib.rs",
            &test("assert!(y);"),
            &test(assertion),
        ))
    };
    assert_eq!(after("#[cfg(not(unix))] assert!(y);"), ["fewer_assertions"]);
    assert_eq!(after("#[cfg(unix)] assert!(y);"), NONE);
    assert_eq!(after("#[cfg(windows)] assert!(y);"), NONE);
}

/// More of them than are tried are called open, which says no more than is known.
#[test]
fn a_condition_with_many_names_is_answered_in_time() {
    let names = |count: usize| {
        let names = (0..count).map(|name| format!("n{name}"));
        names.collect::<Vec<_>>().join(", ")
    };
    let never = |count: usize| {
        let names = names(count);
        with_body(&format!(
            "#[cfg(all(any({names}), not(any({names}))))] assert!(f());"
        ))
    };
    assert_eq!(never(12), NONE_LEFT);
    assert_eq!(never(13), NONE);
    assert_eq!(never(400), NONE);
}

#[test]
fn each_branch_of_a_cfg_if_is_there_where_no_branch_before_it_is() {
    let cfg_if = |arms: &str| within(&format!("cfg_if! {{ {arms} }}\n"));
    each(
        &[
            "if #[cfg(any())] { } else { * }",
            "if #[cfg(test)] { * } else { }",
            "if #[cfg(any())] { } else if #[cfg(test)] { * } else { }",
            // Not what `cfg_if!` reads, so nothing is said of when it is there.
            "if #[cfg(test)] { } else { * } y { }",
            "if ![cfg(any())] { * }",
            "* y",
        ],
        &NONE,
        cfg_if,
    );
    each(
        &[
            "if #[cfg(any())] { * } else { }",
            "if #[cfg(test)] { } else { * }",
            "if #[cfg(unix)] { } else { * }",
            "if #[cfg(unix)] { } else if #[cfg(unix)] { * }",
        ],
        &OFF,
        cfg_if,
    );
}
