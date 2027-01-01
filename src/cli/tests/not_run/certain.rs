//! What is certain without running anything: constant conditions, and an `if` that is always left.
//! Whatever the run decides is no finding.

use super::{NONE, each, edited};

const NONE_LEFT: [&str; 1] = ["fewer_assertions a 1->0 assertions"];

/// The findings if this body takes the place of one that only asserts, without places.
fn rust(body: &str) -> Vec<String> {
    let source = |body: &str| format!("#[test]\nfn a() {{ {body} }}\n");
    let findings = edited("src/lib.rs", &source("assert!(x);"), &source(body));
    without_place(&findings, "src/lib.rs:2")
}

/// The same for Python, where the lines of the body are separated by `/`.
fn python(body: &str) -> Vec<String> {
    let source = |body: &str| format!("def test_a():\n    {}\n", body.replace('/', "\n    "));
    let findings = edited("test_a.py", &source("assert x"), &source(body));
    let findings = without_place(&findings, "test_a.py:1").into_iter();
    findings
        .map(|finding| finding.replace("test_a", "a"))
        .collect()
}

/// `kind name file:line tree counts` without the place. One in another form stays as it is.
fn without_place(findings: &[String], file: &str) -> Vec<String> {
    let place = format!(" {file} new");
    findings.iter().map(|f| f.replace(&place, "")).collect()
}

#[test]
fn an_assertion_in_rust_that_no_run_can_get_to_checks_nothing() {
    each(
        &[
            "if !true { assert!(x); }",
            "if (false) { assert!(x); }",
            "if unsafe { false } { assert!(x); }",
            "if const { false } { assert!(x); }",
            "return [cfg(any())]; assert!(x);",
            "if false && y { assert!(x); }",
            "if y && false { assert!(x); }",
            "if (y || true) && !true { assert!(x); }",
            "if let Some(z) = y && false { assert!(x); }",
            "if y? && false { assert!(x); }",
            "while !true { assert!(x); }",
            "if true { } else { assert!(x); }",
            "if true { } else if y { assert!(x); }",
            "if y { } else if true { } else { assert!(x); }",
            "if true { return; } assert!(x);",
            "if y { return; } else { return; } assert!(x);",
            "if y { return; } else if z { return; } else { return; } assert!(x);",
            "if false { } else { return; } assert!(x);",
            "unsafe { return; } assert!(x);",
            "assert!(x || true);",
            "assert!(!false);",
        ],
        &NONE_LEFT,
        rust,
    );
}

/// Where some run gets to the assertion, or may get to it.
const REACHED: &[&str] = &[
    "if true { assert!(x); }",
    "if true && y { assert!(x); }",
    "if false || y { assert!(x); }",
    "if y { assert!(x); }",
    "if y { } else { assert!(x); }",
    "if y { } else if false { } else { assert!(x); }",
    "if y == false { assert!(x); }",
    "if *true { assert!(x); }",
    "let z = try { y?; return; }; assert!(x);",
    "if y == &&false { assert!(x); }",
    "if y & false { assert!(x); }",
    "if f(false) { } else { assert!(x); }",
    "if f(true) { return; } assert!(x);",
    "match false { _ => { assert!(x); } }",
    "if [false] { assert!(x); }",
    "if y[f(false)] { assert!(x); }",
    "if v.any(|y| y || false) { assert!(x); }",
    "if match y { A => true, _ => false } { assert!(x); }",
    "if y { return; } assert!(x);",
    "if y { return; } else { } assert!(x);",
    "if y { return; } else if z { return; } assert!(x);",
    "if false { return; } assert!(x);",
    "loop { if y { break; } return; } assert!(x);",
    "while true { if y { break; } return; } assert!(x);",
    "match y { A => { return; } _ => {} } assert!(x);",
    "run(|| { return; }); assert!(x);",
    "async { return; }.await; assert!(x);",
    "fn g() { return; } assert!(x);",
    "#[cfg(windows)] if true { return; } assert!(x);",
    "assert!(false && x);",
];

#[test]
fn an_assertion_in_rust_that_some_run_gets_to_counts() {
    each(REACHED, &NONE, rust);
}

#[test]
fn an_assertion_in_python_that_no_run_can_get_to_checks_nothing() {
    each(
        &[
            "if False and y:/    assert x",
            "if not (y or True):/    assert x",
            "if (y := False):/    assert x",
            "lambda: False and self.assertTrue(x)",
            "with sys.exit():/    assert x",
            "if True:/    g()/else:/    assert x",
            "if y:/    g()/elif True:/    g()/else:/    assert x",
            "if True:/    return/assert x",
            "if y:/    return/else:/    return/assert x",
            "if y:/    return/else:/    raise E/assert x",
            "with y:/    return/assert x",
            "with y:/    return 1/assert x",
            "for i in y:/    with z:/        break/    assert x",
            "for i in y:/    with z:/        continue/    assert x",
            "with y:/    with z:/        return/assert x",
            "assert x or True",
        ],
        &NONE_LEFT,
        python,
    );
}

#[test]
fn an_assertion_in_python_that_holds_whatever_the_code_does_checks_nothing() {
    each(
        &[
            "assert True",
            "assert 1",
            "assert 'x'",
            "assert not False",
            "assert 1 == 1",
            "assert 'a' in 'abc', x",
            // The brackets make it a pair, which is never empty.
            "assert (x, 'message')",
            "self.assertTrue(True)",
            "self.assertTrue(1)",
            "self.assertFalse(False)",
            "self.assertFalse(None)",
            "self.assertEqual(1, 1, x)",
            "self.assertIsNone(None)",
        ],
        &NONE_LEFT,
        python,
    );
}

#[test]
fn an_assertion_in_python_that_some_run_gets_to_counts() {
    each(
        &[
            "while assert_ok(x):/    g()",
            "if False or y:/    assert x",
            "if -1:/    assert x",
            "if y:/    g()/elif True:/    assert x/else:/    g()",
            "if y:/    return/assert x",
            "if y:/    return/elif z:/    return/assert x",
            "with pytest.raises(E):/    raise E/assert x",
            "with pytest.raises(E):/    if y:/        raise E/    else:/        raise E/assert x",
            "with pytest.raises(E):/    pytest.skip()/assert x",
            "with y:/    return d[1]/assert x",
            "with y:/    g()/    return/assert x",
            "with y:/    raise E/assert x",
            "with suppress(E):/    if z:/        return/    else:/        return/assert x",
            "skip(x)/assert x",
            "fail(y)/assert x",
            "for i in y:/    if True:/        break/assert x",
            "assert x and False",
        ],
        &NONE,
        python,
    );
}

#[test]
fn an_assertion_in_python_that_can_fail_counts() {
    each(
        &[
            "assert False",
            "assert False, x",
            "assert 0",
            "assert ''",
            "assert None",
            "assert not True",
            "assert ()",
            "assert (*x,)",
            "assert not x",
            "assert -x",
            "assert f'{x}'",
            "assert 1 == x",
            "assert_that(1, 1)",
            "self.assertTrue(False)",
            "self.assertTrue()",
            "self.assertEqual(1, x)",
            "self.assertLogs('app', 'INFO')",
        ],
        &NONE,
        python,
    );
}

/// What a macro of the project makes of its arguments is its own matter.
#[test]
fn only_the_known_macros_compare_just_their_arguments() {
    each(
        &[
            "assert_render_eq!(\"a\", \"b\");",
            "assert_json_ne!(1, 2);",
            "assert_ok!(true);",
        ],
        &NONE,
        rust,
    );
    each(
        &[
            "assert_eq!(1, 1);",
            "debug_assert_ne!(1, 2);",
            "prop_assert_eq!(1, 1);",
        ],
        &NONE_LEFT,
        rust,
    );
}
