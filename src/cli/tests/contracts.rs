//! Contracts that hold a function to less, or ask more of whoever calls it (INV-14).

use super::support::Repo;

const NONE: [&str; 0] = [];

/// The function with these attributes above it.
fn with(attributes: &str) -> String {
    format!("{attributes}\npub fn f(x: u8) -> u8 {{ x }}\n")
}

fn between(before: &str, after: &str) -> Repo {
    Repo::changed(&[("a.rs", before)], &[("a.rs", after)])
}

/// What the report says below `f (helper): weaker contract`, if it does.
fn said(before: &str, after: &str) -> Vec<String> {
    let report = between(before, after).run().stdout;
    let below = report.split_once("  f (helper): weaker contract\n");
    let lines = below.map_or("", |(_, below)| below).lines();
    let lines = lines.take_while(|line| !line.is_empty());
    lines.map(|line| line.trim().to_owned()).collect()
}

fn changed(before: &str, after: &str) -> Vec<String> {
    said(&with(before), &with(after))
}

/// Attributes before and after, and what is said of them.
type Case<'a> = (&'a str, &'a str, &'a [&'a str]);

const WEAKER: &[Case] = &[
    // What stands there twice is gone once.
    (
        "#[ensures(ret>x)]\n#[ensures(ret > x && a)]",
        "#[ensures(a)]",
        &["gone: ensures(ret > x)"],
    ),
    ("#[ensures(ret > x)]", "", &["gone: ensures(ret > x)"]),
    ("#[invariant(x > 1)]", "", &["gone: invariant(x > 1)"]),
    // It is a check that nobody makes any more.
    ("#[requires(x > 1)]", "", &["gone: requires(x > 1)"]),
    (
        "#[ensures(ret < 10)]",
        "#[ensures(ret < 99)]",
        &["gone: ensures(ret < 10)", "new: ensures(ret < 99)"],
    ),
    (
        "#[ensures(ret > x && ret < 10)]",
        "#[ensures(ret > x)]",
        &["gone: ensures(ret < 10)"],
    ),
    (
        "#[ensures((a && b) && c)]",
        "#[ensures(a && c)]",
        &["gone: ensures(b)"],
    ),
    ("#[ensures(a, b)]", "#[ensures(a)]", &["gone: ensures(b)"]),
    (
        "#[ensures(x > 1 -> a && b)]",
        "#[ensures(x > 1 -> a)]",
        &["gone: ensures(x > 1 -> b)"],
    ),
    (
        "#[kani::ensures(|r| a && *r > 1)]",
        "#[kani::ensures(|r| a)]",
        &["gone: kani::ensures(|r| *r > 1)"],
    ),
    (
        "#[ensures(a && b)]",
        "#[ensures(a || b)]",
        &[
            "gone: ensures(a)",
            "gone: ensures(b)",
            "new: ensures(a || b)",
        ],
    ),
    // The caller has to see to more.
    ("", "#[requires(x > 1)]", &["new: requires(x > 1)"]),
    (
        "#[requires(x > 1)]",
        "#[requires(x > 1 && x < 9)]",
        &["new: requires(x < 9)"],
    ),
    // It is asked of somebody else now.
    (
        "#[ensures(x > 1)]",
        "#[requires(x > 1)]",
        &["gone: ensures(x > 1)", "new: requires(x > 1)"],
    ),
];

#[test]
fn a_contract_that_says_less_is_reported_with_what_changed() {
    for (before, after, expected) in WEAKER {
        assert_eq!(changed(before, after), *expected, "{before} {after}");
    }
}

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
        &["gone: ensures(a)", "new: cfg_attr(…, ensures(a))"],
    ),
    (
        "#[ensures(a)]",
        "#[kani::ensures(a)]",
        &["gone: ensures(a)", "new: kani::ensures(a)"],
    ),
];

#[test]
fn a_contract_that_is_checked_in_fewer_builds_is_reported() {
    for (before, after, expected) in CHECKED_LESS {
        assert_eq!(changed(before, after), *expected, "{before} {after}");
        assert_eq!(changed(after, before), NONE, "{after} {before}");
    }
}

/// What says as much as before, or more.
const AS_STRONG: &[(&str, &str)] = &[
    ("", "#[ensures(a)]"),
    ("", "#[invariant(a)]"),
    ("#[ensures(a)]", "#[ensures(a && b)]"),
    ("#[ensures(a && b)]", "#[ensures(b && a)]"),
    ("#[ensures(a && b)]", "#[ensures(a)]\n#[ensures(b)]"),
    ("#[ensures(a, b)]", "#[ensures((b) && (a))]"),
    ("#[ensures(a)]\n#[ensures(a)]", "#[ensures(a)]"),
    (
        "#[ensures(a)]\n#[requires(b)]",
        "#[requires(b)]\n#[ensures(a)]",
    ),
    ("#[ensures(ret>x)]", "#[ensures(\n    ret > x, // why\n)]"),
    ("#[ensures(a)]", "#[contracts::ensures(a)]"),
    ("#[ensures(a, \"why\")]", "#[ensures(a, \"for what\")]"),
    (
        "#[ensures(x -> a && b)]",
        "#[ensures(x -> b)]\n#[ensures(x -> a)]",
    ),
    ("#[ensures(x -> a, \"why\")]", "#[ensures(\n    x -> a,\n)]"),
    ("#[kani::ensures(|r| a)]", "#[kani::ensures(|r| b && a)]"),
    ("#[inline]", "#[must_use]"),
    ("#[test_case(1)]", ""),
    ("#[my::requires_login]", ""),
];

#[test]
fn a_contract_that_says_as_much_or_more_is_no_loss() {
    for (before, after) in AS_STRONG {
        let findings = between(&with(before), &with(after)).findings();
        assert_eq!(findings, NONE, "{before} {after}");
    }
}

/// A `&&` that is not the outermost thing splits nothing.
#[test]
fn a_condition_within_another_is_no_condition_of_its_own() {
    for (before, after) in [
        ("a || b && c", "a || b"),
        ("v.iter().all(|y| a && b)", "v.iter().all(|y| a)"),
        ("if a && b { c } else { d }", "if a { c } else { d }"),
        ("!(a && b)", "!a"),
    ] {
        let found = changed(
            &format!("#[ensures({before})]"),
            &format!("#[ensures({after})]"),
        );
        assert_eq!(found.len(), 2, "{before}: {found:?}");
    }
}

/// The function counts as one that asserts, so it is looked for like a test.
#[test]
fn a_function_that_is_gone_with_its_contract_is_reported() {
    let contract = "#[requires(x > 1)]\n#[ensures(ret > x && ret < 10)]";
    let old = with(contract);
    let found = |new: &str| between(&old, new).findings();
    assert_eq!(found(""), ["helper_vanished f a.rs:3 old 3->0 assertions"]);
    assert_eq!(found(&format!("mod m {{\n{old}}}\n")), NONE);
    assert_eq!(found(&old.replace("fn f", "fn g")), NONE);
    // With another name and another body it is the one that is held to the same.
    let renamed = old.replace("fn f", "fn g").replace("{ x }", "{ x + 1 }");
    assert_eq!(found(&renamed), NONE);
    assert_eq!(between(&old, &renamed).renames(), ["f a.rs:3 -> g a.rs:3"]);
    let weaker = renamed.replace(" && ret < 10", "");
    assert_eq!(
        found(&weaker),
        ["helper_vanished f a.rs:3 old 3->0 assertions"]
    );
}

/// The body is the same then, and that alone is no reason to take it for the old one.
#[test]
fn a_renamed_function_whose_contract_asks_for_less_is_reported() {
    let old = with("#[ensures(a && b)]");
    let new = with("#[ensures(a)]").replace("fn f", "fn g");
    let found = between(&old, &new);
    assert_eq!(
        found.findings(),
        ["helper_vanished f a.rs:2 old 2->0 assertions"]
    );
    assert_eq!(found.renames(), NONE);
}

/// Callers have a new duty only if it is the function that they called before.
#[test]
fn a_new_duty_counts_where_the_function_is_the_same() {
    let old = with("");
    let moved = |new: &str| Repo::changed(&[("a.rs", &old)], &[("b.rs", new)]).findings();
    let weaker = ["weaker_contract f b.rs:2 new"];
    assert_eq!(moved(&with("#[requires(a)]")), weaker);
    let other = with("#[requires(a)]").replace("{ x }", "{ x + 1 }");
    assert_eq!(moved(&other), NONE);
    assert_eq!(
        between(&old, &other).findings_without_lines(),
        ["weaker_contract f a.rs new"]
    );
    assert_eq!(
        between(&old, &format!("mod m {{\n{other}}}\n")).findings(),
        NONE
    );
}

/// A trait says what each of its methods has to keep, and there they have no body.
#[test]
fn a_contract_of_a_method_without_a_body_counts() {
    let source =
        |contract: &str| format!("trait T {{\n{contract}\nfn f(x: [u8; 2]) -> u8;\nfn g();\n}}\n");
    assert_eq!(
        said(
            &source("#[ensures(ret > 1)]"),
            &source("#[ensures(ret > 0)]")
        ),
        ["gone: ensures(ret > 1)", "new: ensures(ret > 0)"]
    );
    // It is still there without one, and callers can get a duty where there was none.
    assert_eq!(
        said(&source("#[ensures(ret > 1)]"), &source("")),
        ["gone: ensures(ret > 1)"]
    );
    assert_eq!(
        said(&source(""), &source("#[requires(x[0] > 1)]")),
        ["new: requires(x[0] > 1)"]
    );
    let gone = between(&source("#[ensures(ret > 1)]"), "").findings();
    assert_eq!(gone, ["helper_vanished f a.rs:3 old 1->0 assertions"]);
    assert_eq!(between(&source(""), "").findings(), NONE);
}

/// `contracts` checks an invariant of an `impl` in each of its methods.
#[test]
fn an_invariant_of_an_impl_holds_for_its_methods() {
    let source = |invariant: &str| {
        format!("{invariant}\nimpl A {{\nfn f(&self) {{ x; }}\n}}\nfn g() {{}}\n")
    };
    assert_eq!(
        said(&source("#[invariant(self.a)]"), &source("")),
        ["gone: invariant(self.a)"]
    );
    assert_eq!(said(&source(""), &source("#[invariant(self.a)]")), NONE);
    // Only an invariant is read there, and of a function's own nothing goes to those within it.
    assert_eq!(said(&source("#[requires(self.a)]"), &source("")), NONE);
    let nested = |contract: &str| format!("{contract}\nfn g() {{ fn f() {{ x; }} }}\n");
    assert_eq!(said(&nested("#[invariant(a)]"), &nested("")), NONE);
}

/// The assertions in a body are counted without those of the contract.
#[test]
fn a_contract_makes_up_for_no_assertion_and_none_for_a_contract() {
    let source = |contract: &str, body: &str| format!("{contract}\n#[test]\nfn f() {{ {body} }}\n");
    let both = source("#[ensures(a)]", "assert!(x);");
    let found = |new: &str| between(&both, new).findings_without_lines();
    assert_eq!(
        found(&source("#[ensures(a)]\n#[ensures(b)]", "")),
        ["fewer_assertions f a.rs new 1->0 assertions"]
    );
    assert_eq!(
        found(&source("", "assert!(x); assert!(y);")),
        ["weaker_contract f a.rs new"]
    );
}

#[test]
fn a_contract_that_is_no_rust_is_compared_as_it_is_written() {
    assert_eq!(
        changed(
            "#[ensures(forall i, j :: a)]",
            "#[ensures(forall i, j :: b)]"
        ),
        ["gone: ensures(j :: a)", "new: ensures(j :: b)"]
    );
    assert_eq!(changed("#[ensures]", ""), NONE);
    assert_eq!(changed("#[ensures()]", ""), NONE);
}
