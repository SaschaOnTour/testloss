//! What keeps a Rust test or its assertions from running, within its file.

use super::{NONE, changed, each, edited, reasons};

const TEST: &str = "#[test]\nfn a() {\n    assert_eq!(f(), 1);\n}\n";

fn under(cfg: &str, source: &str) -> String {
    format!("#[cfg({cfg})]\n{source}")
}

fn after(new: &str) -> Vec<String> {
    edited("src/lib.rs", TEST, new)
}

#[test]
fn a_cfg_that_never_holds_switches_a_test_off() {
    for cfg in [
        "false",
        "any()",
        "not(test)",
        "not(true)",
        "all(test, false)",
        "all(unix, not(all()))",
        "any(false, not(any(test, unix)))",
    ] {
        let off = under(cfg, TEST);
        assert_eq!(after(&off), ["test_ignored a src/lib.rs:3 new"], "{cfg}");
        // It cannot be switched off any further.
        let still_off = format!("#[ignore]\n{off}");
        assert_eq!(edited("src/lib.rs", &off, &still_off), NONE, "{cfg}");
    }
}

#[test]
fn a_cfg_that_holds_in_some_builds_switches_a_test_off_in_the_others() {
    for cfg in [
        "unix",
        "feature = \"slow\"",
        "not(windows)",
        "all(test, unix)",
        "any(unix, false)",
    ] {
        let some = under(cfg, TEST);
        assert_eq!(after(&some), ["test_ignored a src/lib.rs:3 new"], "{cfg}");
        let never = under("false", TEST);
        assert_eq!(edited("src/lib.rs", &some, &never).len(), 1, "{cfg}");
    }
}

#[test]
fn a_cfg_that_holds_in_every_test_run_switches_nothing_off() {
    each(
        &[
            "test",
            "true",
            "all()",
            "any(test, unix)",
            "all(test, true)",
            "not(false)",
        ],
        &NONE,
        |cfg| after(&under(cfg, TEST)),
    );
}

#[test]
fn a_cfg_counts_for_everything_in_its_module_or_file() {
    let module = |outer: &str, inner: &str| format!("{outer}mod t {{ {inner}\n{TEST}}}\n");
    let plain = module("", "");
    for off in [
        module("#[cfg(false)] ", ""),
        module("", "#![cfg(false)]"),
        format!("#![allow(x)] #![cfg(false)] {plain}"),
    ] {
        assert_eq!(
            edited("src/lib.rs", &plain, &off),
            ["test_ignored a src/lib.rs:3 new"],
            "{off}"
        );
    }
    let beside = format!("#[cfg(false)] mod u {{}} {plain}");
    assert_eq!(edited("src/lib.rs", &plain, &beside), NONE);
}

#[test]
fn a_function_that_is_no_test_cannot_be_switched_off() {
    let helper = "fn check() { assert!(x); }\n";
    let off = format!("#[cfg(unix)] {helper}");
    assert_eq!(edited("src/lib.rs", helper, &off), NONE);
}

fn test(body: &str) -> String {
    format!("#[test]\nfn a() {{\n{body}\n}}\n")
}

#[test]
fn an_assertion_behind_a_return_is_not_reached() {
    each(
        &[
            "return; assert_eq!(f(), 1);",
            "g(); return Ok(()); assert_eq!(f(), 1);",
            "if x { g() } return; { assert_eq!(f(), 1); }",
            "if false { assert_eq!(f(), 1); }",
            "while false { assert_eq!(f(), 1); }",
        ],
        &["fewer_assertions a src/lib.rs:2 new 1->0 assertions"],
        |body| after(&test(body)),
    );
}

#[test]
fn an_assertion_that_something_can_reach_counts() {
    each(
        &[
            "if x { return; } assert_eq!(f(), 1);",
            "let Some(x) = y else { return }; assert_eq!(f(), 1);",
            "let g = |x| return x; assert_eq!(f(), 1);",
            "return assert_eq!(f(), 1);",
            "if x { g() } else { assert_eq!(f(), 1); }",
            "if false { g() } else { assert_eq!(f(), 1); }",
        ],
        &NONE,
        |body| after(&test(body)),
    );
}

#[test]
fn a_table_behind_a_return_holds_no_cases() {
    let test = |body: &str| format!("#[test]\nfn a() {{ {body} }}\n");
    let (before, after) = (test("return; f([1, 2]);"), test("return; f([1]);"));
    assert_eq!(edited("src/lib.rs", &before, &after), NONE);
}

#[test]
fn an_assertion_about_constants_checks_nothing() {
    let test = |assertion: &str| format!("#[test]\nfn a() {{\n    {assertion}\n}}\n");
    each(
        &[
            "assert_eq!(1, 1);",
            "assert_eq!(-1, -1, \"{x}\");",
            "assert_ne!(1, 2);",
            "assert!(true);",
            "assert!(1 == 1, \"{}\", f());",
            "assert!(true, concat!(x));",
            "assert_eq!(1, 1, concat!(x));",
            "assert_eq!(true, true);",
        ],
        &["fewer_assertions a src/lib.rs:2 new 1->0 assertions"],
        |assertion| after(&test(assertion)),
    );
    for (before, now) in [
        // It fails wherever it is reached, so it checks that it is not.
        ("assert!(x);", "assert!(false);"),
        ("assert!(x);", "assert!(false, \"unreachable\");"),
        ("assert_eq!(f(), 1);", "assert_eq!(1, f());"),
        ("assert!(x);", "assert!((x));"),
        (
            "insta::assert_snapshot!(f());",
            "insta::assert_snapshot!(\"a\", \"b\");",
        ),
    ] {
        assert_eq!(
            edited("src/lib.rs", &test(before), &test(now)),
            NONE,
            "{now}"
        );
    }
}

#[test]
fn the_report_says_that_an_assertion_is_there_but_idle() {
    let idle = "#[test]\nfn a() {\n    return;\n    assert_eq!(f(), 1);\n}\n";
    let said = reasons(&[("src/lib.rs", TEST)], &[("src/lib.rs", idle)]);
    let idle = "assertions that are never reached or compare constants are not counted, here 1";
    assert_eq!(said, [idle]);
    let gone = "#[test]\nfn a() {}\n";
    assert_eq!(
        reasons(&[("src/lib.rs", TEST)], &[("src/lib.rs", gone)]),
        NONE
    );
    // As many as before, so they are not what the finding is about.
    let test = |assertions: &str| format!("#[test]\nfn a() {{ assert!(true); {assertions} }}\n");
    let (two, one) = (test("assert!(x); assert!(y);"), test("assert!(x);"));
    assert_eq!(
        reasons(&[("src/lib.rs", &two)], &[("src/lib.rs", &one)]),
        NONE
    );
}

#[test]
fn only_the_attributes_at_its_beginning_hold_for_a_file() {
    assert_eq!(after(&format!("some![cfg(false)]; {TEST}")), NONE);
}

#[test]
fn a_test_in_another_function_does_not_run() {
    let b = "#[test]\nfn b() { assert!(y); }\n";
    let old = format!("#[test]\nfn a() {{ assert!(x); }}\n{b}");
    let new = format!("#[test]\nfn a() {{ assert!(x);\n{b}}}\n");
    assert_eq!(edited("a.rs", &old, &new), ["test_ignored b a.rs:4 new"]);
    assert_eq!(
        reasons(&[("a.rs", &old)], &[("a.rs", &new)]),
        ["it stands in a function, where no test run looks"]
    );
}

/// Where a condition stands is no loss, only how often it holds.
#[test]
fn a_condition_that_only_moves_takes_nothing_away() {
    let package = ("Cargo.toml", "[package]\nname = \"x\"\n");
    let test = "#[test]\nfn a() {\n    assert!(x);\n}\n";
    let compared = |before: (&str, &str), after: (&str, &str)| {
        let [old, new] = [before.1, after.1].map(|head| format!("{head}{test}"));
        changed(
            &[package, ("src/lib.rs", before.0), ("src/u.rs", &old)],
            &[package, ("src/lib.rs", after.0), ("src/u.rs", &new)],
        )
    };
    for cfg in ["unix", "feature = \"net\"", "any()"] {
        let (at_mod, in_file) = (format!("#[cfg({cfg})] mod u;"), format!("#![cfg({cfg})]\n"));
        assert_eq!(compared((&at_mod, ""), ("mod u;", &in_file)), NONE, "{cfg}");
        assert_eq!(compared(("mod u;", &in_file), (&at_mod, "")), NONE, "{cfg}");
    }
    assert_eq!(
        compared(("#[cfg(unix)] mod u;", ""), ("mod u;", "#![cfg(any())]\n")).len(),
        1
    );
}

#[test]
fn of_cfg_if_each_branch_has_its_own_condition() {
    let a = "#[test]\nfn a() { assert!(x); }\n";
    for (source, is_off) in [
        (
            format!("cfg_if! {{ if #[cfg(test)] {{ }} else {{\n{a}}} }}"),
            true,
        ),
        (
            format!("cfg_if! {{ if #[cfg(unix)] {{\n{a}}} else {{ }} }}"),
            true,
        ),
        (
            format!("cfg_if! {{ if #[cfg(unix)] {{ }} else {{\n{a}}} }}"),
            true,
        ),
        (
            format!("cfg_if! {{ if #[cfg(not(test))] {{ }} else {{\n{a}}} }}"),
            false,
        ),
        (
            format!("cfg_if! {{ if #[cfg(test)] {{\n{a}}} else {{ }} }}"),
            false,
        ),
        (
            format!("cfg_if! {{ if #[cfg(any())] {{ }} else if #[cfg(test)] {{\n{a}}} }}"),
            false,
        ),
    ] {
        let found = edited("a.rs", a, &source);
        let kinds: Vec<_> = found.iter().filter_map(|f| f.split(' ').next()).collect();
        let expected = is_off.then_some("test_ignored");
        assert_eq!(kinds, Vec::from_iter(expected), "{source}");
    }
}
