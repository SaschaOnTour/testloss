//! Tests without a test attribute, and tests that check through helpers.

use crate::support::Repo;

const NONE: [&str; 0] = [];

/// A suite whose one member is called from the only function with a test attribute.
fn suite(member: &str, call: &str) -> String {
    format!(
        "{member}
pub fn suite<S: Store>(store: &S) {{
    {call}
}}
#[test]
fn memory_store() {{
    suite(&Memory::new());
}}
"
    )
}

fn edited(before: &str, after: &str) -> Vec<String> {
    Repo::changed(&[("src/lib.rs", before)], &[("src/lib.rs", after)]).findings()
}

fn deleted_with_its_call(member: &str) -> Vec<String> {
    edited(&suite(member, "test_filters(store);"), &suite("", ""))
}

#[test]
fn a_suite_member_that_asserts_through_a_helper_has_vanished() {
    assert_eq!(
        deleted_with_its_call(
            "pub fn test_filters<S: Store>(s: &S) {\n    assert_one(s.all());\n}"
        ),
        ["test_vanished test_filters src/lib.rs:1 old 1->0 tests"]
    );
}

#[test]
fn a_suite_member_that_only_expects_has_vanished() {
    assert_eq!(
        deleted_with_its_call(
            "pub(crate) async fn test_filters<S: Store>(s: &S) {\n    s.all().expect(\"all\");\n}"
        ),
        ["test_vanished test_filters src/lib.rs:1 old 1->0 tests"]
    );
}

#[test]
fn a_suite_member_moved_to_another_crate_is_no_loss() {
    let member = "pub fn test_filters<S: Store>(s: &S) {\n    s.all().expect(\"all\");\n}\n";
    let repo = Repo::changed(
        &[("crates/a/src/lib.rs", member)],
        &[("crates/b/src/suites.rs", member)],
    );
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn a_deleted_helper_without_an_assertion_is_no_loss() {
    assert_eq!(
        edited("fn store() -> Memory {\n    Memory::new()\n}\n", ""),
        NONE
    );
}

#[test]
fn a_deleted_helper_with_an_assertion_has_vanished() {
    assert_eq!(
        edited("fn check(n: u8) {\n    assert!(n > 0);\n}\n", ""),
        ["helper_vanished check src/lib.rs:1 old 1->0 assertions"]
    );
}

#[test]
fn one_of_two_calls_of_an_asserting_helper_is_dropped() {
    let test = |calls: &str| format!("#[test]\nfn runs() {{\n    {calls}\n}}\n");
    assert_eq!(
        edited(
            &test("assert_still_running(&a); guard.assert_still_running();"),
            &test("assert_still_running(&a);")
        ),
        ["fewer_assertions runs src/lib.rs:2 new 2->1 assertions"]
    );
}

#[test]
fn an_assertion_may_become_a_call_of_an_asserting_helper() {
    let test = |check: &str| format!("#[test]\nfn runs() {{\n    {check}\n}}\n");
    for before in ["assert!(x);", "assert_eq!(x, 1);"] {
        for after in [
            "assert_x(x);",
            "x.assert_x::<Vec<u8>>();",
            "assert_x::<[u8; 1]>();",
        ] {
            assert_eq!(
                edited(&test(before), &test(after)),
                NONE,
                "{before} {after}"
            );
        }
    }
}

#[test]
fn a_test_named_as_one_can_lose_its_attribute() {
    let test = "fn test_runs() {\n    assert!(x);\n}\n";
    assert_eq!(
        edited(&format!("#[test]\n{test}"), test),
        ["test_attribute_lost test_runs src/lib.rs:1 new"]
    );
}
