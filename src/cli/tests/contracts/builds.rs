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

fn inside(one: &str) -> String {
    one.trim_matches(['#', '[', ']']).to_owned()
}

#[test]
fn a_contract_that_is_checked_in_other_builds_is_reported() {
    for (before, after) in CHECKED_ELSEWHERE {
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
        // What asks the caller for something in more builds is a new duty there.
        let is_duty = before.contains("requires");
        let more = is_duty.then(|| format!("new: {}", inside(before).replace("contracts::", "")));
        let more: Vec<_> = more.into_iter().collect();
        assert_eq!(changed(after, before), more, "{after} {before}");
    }
}

/// What only a released program checks is a contract as well, though no test sees it.
#[test]
fn a_contract_outside_the_tests_counts() {
    let production = "#[cfg_attr(not(test), ensures(a))]";
    let gone = ["gone: cfg_attr(not(test), ensures(a))"];
    assert_eq!(changed(production, ""), gone);
    let asked = "#[cfg_attr(not(test), requires(a))]";
    let new = ["new: cfg_attr(not(test), requires(a))"];
    assert_eq!(changed("", asked), new);
    // In no build at all.
    assert_eq!(changed("#[cfg_attr(any(), ensures(a))]", ""), NONE);
    assert_eq!(changed("", "#[cfg_attr(any(), requires(a))]"), NONE);
}

/// Conditions that leave out no build in which the function is there.
#[test]
fn a_contract_that_every_build_still_checks_is_none_that_was_lost() {
    for after in [
        "#[cfg_attr(all(), ensures(a))]",
        "#[cfg_attr(unix, ensures(a))] #[cfg_attr(not(unix), ensures(a))]",
        "#[cfg_attr(test, ensures(a))] #[cfg_attr(not(test), debug_ensures(a), ensures(a))]",
        "#[cfg(unix)] #[cfg_attr(unix, ensures(a))]",
    ] {
        assert_eq!(changed("#[ensures(a)]", after), NONE, "{after}");
    }
    let proof = "#[cfg_attr(kani, kani::ensures(a))]";
    assert_eq!(changed("#[kani::ensures(a)]", proof), NONE);
}

/// Only the builds count in which the function is there before and after.
#[test]
fn a_contract_is_compared_where_the_function_is_there() {
    for (before, after) in [
        (
            "#[cfg(unix)] #[ensures(a)]",
            "#[cfg_attr(unix, ensures(a))]",
        ),
        (
            "#[cfg(unix)]",
            "#[cfg(unix)] #[cfg_attr(not(unix), requires(a))]",
        ),
        (
            "#[cfg(unix)] #[cfg_attr(not(unix), ensures(a))]",
            "#[cfg(unix)]",
        ),
        ("#[cfg(unix)] #[requires(a)]", "#[requires(a)]"),
        (
            "#[cfg(unix)]",
            "#[cfg(any(unix, x))] #[cfg_attr(not(unix), requires(a))]",
        ),
        (
            "#[cfg(any(unix, x))] #[cfg_attr(not(unix), ensures(a))]",
            "#[cfg(unix)]",
        ),
    ] {
        assert_eq!(changed(before, after), NONE, "{before} {after}");
    }
    let half = changed("#[ensures(a)]", "#[cfg_attr(unix, ensures(a))]");
    assert_eq!(
        half,
        ["gone: ensures(a)", "new: cfg_attr(unix, ensures(a))"]
    );
}

/// More names than can be tried are no reason to doubt what did not change.
#[test]
fn a_contract_under_many_conditions_is_the_same_as_itself() {
    let features: Vec<_> = (0..20).map(|one| format!("feature = \"{one}\"")).collect();
    let many = format!("#[cfg_attr(any({}), ensures(a))]", features.join(", "));
    let other = "#[cfg_attr(unix, ensures(a))]";
    let both = format!("{many} {other}");
    assert_eq!(changed(&both, &both), NONE);
    assert_eq!(changed(&both, &format!("{other} {many}")), NONE);
    assert_eq!(changed(&both, &many).len(), 1);
}
