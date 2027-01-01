//! What is read as a test and an assertion in Rust (INV-4, INV-7).

use crate::support::Repo;

/// The checks that vanish when the file is emptied, as `name before->after unit`.
fn read(source: &str) -> Vec<String> {
    let findings = Repo::changed(&[("a.rs", source)], &[("a.rs", "")]).findings();
    let short = findings.iter().map(|finding| {
        let words: Vec<_> = finding.split(' ').collect();
        format!("{} {}", words[1], words[4..].join(" "))
    });
    short.collect()
}

fn edited(before: &str, after: &str) -> Vec<String> {
    Repo::changed(&[("a.rs", before)], &[("a.rs", after)]).findings_without_lines()
}

#[test]
fn every_kind_of_test_attribute_is_known() {
    let source = "
#[test] fn a() {}
#[tokio::test(flavor = \"multi_thread\")] pub(crate) async fn b() {}
#[wasm_bindgen_test] fn c() {}
#[rstest] #[case(1)] fn d(#[case] n: u8) {}
#[cfg_attr(unix, test)] fn e() {}
#[test_helper] fn no() {}
";
    let tests = ["a", "b", "c", "d", "e"].map(|name| format!("{name} 1->0 tests"));
    assert_eq!(read(source), tests);
}

/// The name of an assertion also names other things.
#[test]
fn only_a_call_is_an_assertion() {
    let asserted = |statement: &str| read(&format!("fn helper() {{ {statement} }}"));
    for call in [
        "assert_valid(1);",
        "assert_valid::<A>(1);",
        "assert_valid::<fn(A) -> B>(1);",
        "a::assert_valid(1);",
    ] {
        assert_eq!(asserted(call), ["helper 1->0 assertions"], "{call}");
    }
    for no_call in [
        "assert_valid[0];",
        "assert_valid { a: 1 };",
        "S { assert_valid: f(1) };",
        "assert_valid::f(1);",
        "assert_valid::<A>::f;",
        "let assert_valid = (1);",
        "let assert_valid: Vec<A> = (1);",
        "a < assert_valid && b > (1);",
    ] {
        assert_eq!(asserted(no_call), [""; 0], "{no_call}");
    }
}

#[test]
fn functions_in_proptest_are_tests() {
    let source = "proptest! {
    #![proptest_config(Config::default())]
    /// Text.
    fn a(n in strategy(1), m in 0..9u8) { fn inner() {} prop_assert!(n > m); }
}
";
    assert_eq!(read(source), ["a 1->0 tests"]);
}

#[test]
fn a_function_without_a_body_has_no_fate() {
    let source = "trait T {\n    fn test_a(&self);\n    fn b(&self) -> [u8; 2];\n}\ntype F = fn(u8) -> u8;\n";
    assert_eq!(read(source), [""; 0]);
}

#[test]
fn the_body_is_found_behind_any_signature() {
    let source = "
fn a<const N: usize>(x: [u8; N]) -> Wrap<{ N + 1 }> where F: Fn(u8) -> u8 { assert!(x); }
extern \"C\" fn b() -> impl Fn() -> Vec<Vec<u8>> { assert!(x); }
const unsafe fn r#match() { assert!(x); }
";
    let helpers = ["a", "b", "match"].map(|name| format!("{name} 1->0 assertions"));
    assert_eq!(read(source), helpers);
}

#[test]
fn an_assertion_belongs_to_the_innermost_function() {
    let source = "
fn outer() {
    fn inner() { assert!(a); }
    let closure = || { assert!(b); };
    vec![1].iter().for_each(|_| if x { match y { _ => debug_assert_ne!(c, d) } });
    macro_of_ours! { prop_assert_eq!(e, f); }
}
";
    assert_eq!(
        read(source),
        ["outer 3->0 assertions", "inner 1->0 assertions"]
    );
}

#[test]
fn a_definition_or_mention_of_an_asserting_function_is_no_assertion() {
    let source = "
use x::assert_a;
fn user() { let f = assert_a; f(); fn assert_none(); assert_a = 1; }
fn assert_a() { x(); }
";
    assert_eq!(read(source), [""; 0]);
}

#[test]
fn an_attribute_belongs_to_the_function_below_it_only() {
    assert_eq!(read("#[test]\nconst A: u8 = 1;\nfn a() {}\n"), [""; 0]);
    assert_eq!(
        read("#[test]\nstatic A: u8 = 1; mod m { fn a() {} }\n"),
        [""; 0]
    );
}

#[test]
fn formatting_and_comments_are_no_change() {
    let old = "#[test]\nfn a() { run(1, 2); }\n";
    let new = "/// Words.\n#[test]\nfn a() {\n    run(\n        1, // one\n        2,\n    );\n}\n";
    let repo = Repo::changed(&[("a.rs", old)], &[("a.rs", &new.replace("fn a", "fn b"))]);
    assert_eq!(repo.findings(), [""; 0]);
    assert_eq!(repo.renames().len(), 1);
}

#[test]
fn a_shebang_and_a_byte_order_mark_are_no_errors() {
    for start in [
        "#!/usr/bin/env run\n",
        "\u{feff}",
        "\u{feff}#!/bin/x\n",
        "#![allow(x)]\n",
        "#!",
    ] {
        let source = format!("{start}#[test] fn a() {{}}\n");
        let source = if start == "#!" { start } else { &source };
        let expected = if start == "#!" {
            vec![]
        } else {
            vec!["a 1->0 tests".to_owned()]
        };
        assert_eq!(read(source), expected, "{start:?}");
    }
}

#[test]
fn a_comparison_with_a_truth_value_is_a_condition() {
    let test = |assertion: &str| format!("#[test]\nfn a() {{ {assertion} }}\n");
    assert_eq!(
        edited(&test("assert_eq!(x, true);"), &test("assert!(x);")),
        [""; 0]
    );
    assert_eq!(
        edited(&test("assert_ne!(false, x);"), &test("assert!(x);")),
        [""; 0]
    );
    assert_eq!(
        edited(&test("assert_eq!(x, is(true));"), &test("assert!(x);")),
        ["weaker_assertions a a.rs new 1->0 comparisons"]
    );
}

#[test]
fn a_comparison_is_missed_even_beside_new_assertions() {
    let test = |body: &str| format!("#[test]\nfn a() {{ {body} }}\n");
    assert_eq!(
        edited(
            &test("assert_eq!(x, 1); assert_eq!(y, 1);"),
            &test("assert!(x); assert!(z); assert_eq!(y, 1);")
        ),
        ["weaker_assertions a a.rs new 2->1 comparisons"]
    );
}

#[test]
fn a_test_ignored_in_some_builds_can_become_ignored_in_all() {
    let test = |attribute: &str| format!("#[test]\n{attribute}\nfn a() {{}}\n");
    let sometimes = test("#[cfg_attr(windows, allow(x), ignore)]");
    let always = test("#[ignore = \"slow\"]");
    assert_eq!(edited(&sometimes, &always), ["test_ignored a a.rs new"]);
    assert_eq!(edited(&always, &sometimes), [""; 0]);
}

#[test]
fn a_lost_should_panic_is_reported() {
    let test = |attribute: &str| format!("#[test]\n{attribute}\nfn a() {{}}\n");
    let old = test("#[should_panic(expected = \"x\")]");
    assert_eq!(edited(&old, &test("")), ["should_panic_lost a a.rs new"]);
    assert_eq!(edited(&test(""), &old), [""; 0]);
}

#[test]
fn deeply_nested_code_is_read_and_too_deep_code_is_an_error() {
    let nested = |depth: usize| {
        let (open, close) = ("(".repeat(depth), ")".repeat(depth));
        format!("#[test]\nfn a() {{ {open}{close} }}\n")
    };
    // The body is a pair of brackets itself.
    assert_eq!(read(&nested(999)), ["a 1->0 tests"]);
    let run = Repo::new(&[("a.rs", &nested(100_000))]).run(&["--base", "HEAD"]);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("a.rs:2:1009: brackets"),
        "{}",
        run.stderr
    );
}

#[test]
fn only_the_attribute_of_a_function_makes_it_a_test() {
    for source in [
        "#[cfg_attr(test, allow(x))] fn a() {}",
        "m! { #(test) fn a() {} }",
        "m! { + [test] fn a() {} }",
        "m! { #[test] word fn a() {} }",
    ] {
        assert_eq!(read(source), [""; 0], "{source}");
    }
}

#[test]
fn a_name_that_is_not_called_is_no_assertion() {
    for body in [
        "let assert_a = (1);",
        "if assert_a && !(b) {}",
        "x(assert_a::<u8>);",
    ] {
        assert_eq!(read(&format!("fn a() {{ {body} }}\n")), [""; 0], "{body}");
    }
}

#[test]
fn braces_between_angles_are_not_the_body() {
    for generics in [
        "F: Fn() -> [u8; 1], const N: usize = { 3 }",
        "T: A<u8>, const N: usize = { 1 }",
    ] {
        let source = format!("fn a<{generics}>() {{ assert!(x); }}\n");
        assert_eq!(read(&source), ["a 1->0 assertions"], "{generics}");
    }
}

#[test]
fn functions_of_one_name_are_told_apart_by_their_modules() {
    let module = |name: &str, body: &str| format!("mod {name} {{ fn x() {{ {body} }} }}\n");
    let old = module("a", "assert!(a); assert!(b);") + &module("b", "assert!(c);");
    let new = module("b", "assert!(d);") + &module("a", "assert!(e);");
    assert_eq!(
        Repo::changed(&[("a.rs", &old)], &[("a.rs", &new)]).findings(),
        ["fewer_assertions x a.rs:2 new 2->1 assertions"]
    );
}

#[test]
fn a_test_that_was_ignored_all_along_is_no_loss() {
    let test =
        |attributes: &str, body: &str| format!("#[test]\n{attributes}\nfn a() {{ {body} }}\n");
    assert_eq!(
        edited(&test("#[ignore]", "x();"), &test("#[ignore]", "y();")),
        [""; 0]
    );
    let sometimes = "#[cfg_attr(windows, ignore)]";
    let both = format!("{sometimes} #[ignore]");
    assert_eq!(
        edited(&test(sometimes, ""), &test(&both, "")),
        ["test_ignored a a.rs new"]
    );
}

#[test]
fn a_call_that_was_there_before_makes_up_for_no_comparison() {
    let test = |body: &str| format!("#[test]\nfn a() {{ {body} assert_x(x); }}\n");
    assert_eq!(
        edited(&test("assert_eq!(x, 1);"), &test("assert!(x);")),
        ["weaker_assertions a a.rs new 1->0 comparisons"]
    );
}

#[test]
fn a_helper_that_became_a_test_can_have_lost_assertions() {
    assert_eq!(
        edited(
            "fn a() { assert!(x); assert!(y); }\n",
            "#[test]\nfn a() { assert!(x); }\n"
        ),
        ["fewer_assertions a a.rs new 2->1 assertions"]
    );
}
