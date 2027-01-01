//! In which builds a contract is checked (INV-14).

use super::{Case, NONE, changed};

/// Where it is checked less often, it says the same and holds the program to less.
const CHECKED_LESS: &[Case] = &[
    (
        "#[ensures(a)]",
        "#[debug_ensures(a)]",
        &["gone: ensures(a)", "new: debug_ensures(a)"],
    ),
    (
        "#[contracts::requires(a)]",
        "#[contracts::test_requires(a)]",
        &["gone: requires(a)", "new: test_requires(a)"],
    ),
    (
        "#[debug_invariant(a)]",
        "#[test_invariant(a)]",
        &["gone: debug_invariant(a)", "new: test_invariant(a)"],
    ),
    (
        "#[ensures(a)]",
        "#[cfg_attr(test, ensures(a))]",
        &["gone: ensures(a)", "new: cfg_attr(test, ensures(a))"],
    ),
    (
        "#[ensures(a)]",
        "#[cfg_attr(not(x), cfg_attr(any( y ), ensures(a)))]",
        &[
            "gone: ensures(a)",
            "new: cfg_attr(not(x), any( y ), ensures(a))",
        ],
    ),
    (
        "#[ensures(a)]",
        "#[kani::ensures(a)]",
        &["gone: ensures(a)", "new: kani::ensures(a)"],
    ),
];

/// Checked in other builds, of which none are all the others.
const CHECKED_ELSEWHERE: &[(&str, &str)] = &[
    ("#[debug_ensures(a)]", "#[cfg_attr(test, ensures(a))]"),
    ("#[debug_ensures(a)]", "#[kani::ensures(a)]"),
    ("#[test_ensures(a)]", "#[kani::ensures(a)]"),
    ("#[test_ensures(a)]", "#[cfg_attr(test, kani::ensures(a))]"),
    (
        "#[debug_ensures(a)]",
        "#[cfg_attr(debug_assertions, kani::ensures(a))]",
    ),
    (
        "#[test_ensures(a)]",
        "#[cfg_attr(feature = \"x\", ensures(a))]",
    ),
    (
        "#[cfg_attr(feature = \"x\", ensures(a))]",
        "#[cfg_attr(feature = \"y\", ensures(a))]",
    ),
];

#[test]
fn a_contract_that_is_checked_in_other_builds_is_reported() {
    for (before, after) in CHECKED_ELSEWHERE {
        let inside = |one: &str| one.trim_matches(['#', '[', ']']).to_owned();
        let expected = [
            format!("gone: {}", inside(before)),
            format!("new: {}", inside(after)),
        ];
        assert_eq!(changed(before, after), expected);
    }
}

#[test]
fn a_contract_that_is_checked_in_fewer_builds_is_reported() {
    for (before, after, expected) in CHECKED_LESS {
        assert_eq!(changed(before, after), *expected, "{before} {after}");
        assert_eq!(changed(after, before), NONE, "{after} {before}");
    }
}
