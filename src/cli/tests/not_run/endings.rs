//! Which ends of an expression, a loop or a block are certain, in Rust and in Python.

use super::{NONE, each, edited};

const NONE_LEFT: [&str; 1] = ["fewer_assertions a 1->0 assertions"];

fn rust(body: &str) -> Vec<String> {
    let test = |body: &str| format!("#[test]\nfn a() {{ {body} }}\n");
    without_places(&edited("a.rs", &test("assert!(x);"), &test(body)))
}

/// A `/` in the body stands for a new line.
fn python(body: &str) -> Vec<String> {
    let test = |body: &str| format!("def test_a():\n    {}\n", body.replace('/', "\n    "));
    without_places(&edited("test_a.py", &test("assert x"), &test(body)))
}

fn without_places(findings: &[String]) -> Vec<String> {
    let parts = findings.iter().map(|finding| finding.split(' '));
    let kept = parts.map(|parts| {
        let kept = parts.filter(|part| !part.contains(':') && *part != "new");
        kept.collect::<Vec<_>>().join(" ").replace("test_a", "a")
    });
    kept.collect()
}

#[test]
fn what_rust_computes_only_under_a_constant_is_known() {
    each(
        &[
            "false && { assert!(x); y };",
            "true || { assert!(x); y };",
            "let z = y && false && f(assert!(x));",
            "if { false } { assert!(x); }",
            "while { false } { assert!(x); }",
            "if { false } { } else { return; } assert!(x);",
            "if cfg!(any()) { assert!(x); }",
            "match y { A if false => { assert!(x); } _ => {} }",
        ],
        &NONE_LEFT,
        rust,
    );
    each(
        &[
            "true && { assert!(x); y };",
            "y || { assert!(x); z };",
            "if { true } { assert!(x); }",
            "if { false } { return; } assert!(x);",
            "if { y; false } { return; } else { assert!(x); }",
            "if cfg!(unix) { return; } assert!(x);",
            "match y { A if z => { assert!(x); } _ => {} }",
        ],
        &NONE,
        rust,
    );
}

#[test]
fn what_stands_behind_the_end_of_a_rust_block_is_known() {
    each(
        &[
            "#[allow(unreachable_code)] return; assert!(x);",
            "#[cfg(test)] return; assert!(x);",
            "let y = return; assert!(x);",
            "f(return, assert!(x));",
            "let Some(y) = (return) else { assert!(x); };",
            "let Some(y) = z else { return; assert!(x); };",
            "match y { A => return, B => { return; } } assert!(x);",
            "match (return) { _ => { assert!(x); } }",
            "loop { return; } assert!(x);",
            "while true { return; } assert!(x);",
            "while (return) { assert!(x); }",
            "loop { y(); } assert!(x);",
            "loop { debug_assert!(true); println!(); } assert!(x);",
            "loop { if y { continue; } } assert!(x);",
            "'a: loop { loop { break 'a; } assert!(x); }",
            "panic!(); assert!(x);",
            "match y { A => std::panic!(), _ => todo!() } assert!(x);",
            "for i in y { break; assert!(x); }",
            "loop { continue; assert!(x); }",
            "{ return; } assert!(x);",
            "const { loop {} } assert!(x);",
            "run(|| { return; assert!(x); });",
            "run(async { return; assert!(x); });",
            "run! { return; assert!(x); }",
            "run!(y, false && f(assert!(x)), z);",
            "run! { y => { return; assert!(x); } }",
        ],
        &NONE_LEFT,
        rust,
    );
    each(
        &[
            "#[cfg(unix)] return; assert!(x);",
            "#[cfg_attr(test, cfg(any()))] return; assert!(x);",
            "match y { A if z => return, _ => {} } assert!(x);",
            "let Some(y) = z else { return; }; assert!(x);",
            "'a: loop { loop { break 'a; } } assert!(x);",
            "'a: { if y { break 'a; } return; } assert!(x);",
            "loop { if y { break; } } assert!(x);",
            "loop { stop!(); return; } assert!(x);",
            "loop { dbg!(match y { A => break, B => 1 }); } assert!(x);",
            "loop { println!(\"{}\", if y { break } else { 1 }); } assert!(x);",
            "loop { z![{ break; }]; assert!({ if y { break } z }); } assert!(x);",
            "loop { panic!(\"{}\", match y { A => break, B => 1 }); } assert!(x);",
            "match y { A => panic!(), _ => {} } assert!(x);",
            "for i in y { return; } assert!(x);",
            "while y { return; } assert!(x);",
            "y?; assert!(x);",
            "let y = try { z?; }; assert!(x);",
            "run!(return, assert!(x));",
        ],
        &NONE,
        rust,
    );
}

/// What stands in an item of any kind is followed.
#[test]
fn the_end_of_a_function_is_known_wherever_it_stands() {
    let frames = [
        "impl A { fn a() { * } }",
        "trait A { fn a() { * } }",
        "proptest! { #[test] fn a(y in z) { * } }",
    ];
    for frame in frames {
        let source = |body: &str| format!("{}\n", frame.replace('*', body));
        let found = edited(
            "a.rs",
            &source("assert!(x); assert!(y);"),
            &source("assert!(x); return; assert!(y);"),
        );
        assert_eq!(
            without_places(&found),
            ["fewer_assertions a 2->1 assertions"],
            "{frame}"
        );
    }
}

/// What an item holds runs when it is called, wherever it stands.
#[test]
fn a_function_behind_the_end_of_another_still_asserts() {
    let source = |before: &str| {
        format!(
            "fn a() {{ {before} fn b() {{ assert!(x); }} trait T {{ fn c() {{ assert!(y); }} }} \
             impl U {{ fn d() {{ return; }} fn e() {{ assert!(z); }} }} }}\n"
        )
    };
    each(&["return;", "if false {", "loop {} {"], &NONE, |before| {
        let end = "}".repeat(before.matches('{').count() - before.matches('}').count());
        let new = source(before).replace("}\n", &format!("}}{end}\n"));
        edited("a.rs", &source(""), &new)
    });
}

/// What Python never computes.
const NOT_COMPUTED: &[&str] = &[
    "False and assert_x(y)",
    "True or assert_x(y)",
    "z = y and 0 and assert_x(y)",
    "assert_x(y) if False else z",
    "z if True else assert_x(y)",
    "g(not (1 and assert_x(y) and False)) if () else z",
    "sys.exit() or assert_x(y)",
    "g(sys.exit(), assert_x(y))",
];

/// What it computes in some run at least.
const COMPUTED: &[&str] = &[
    "True and assert_x(y)",
    "False or assert_x(y)",
    "z and assert_x(y)",
    "assert_x(y) if z else 1",
    "1 if False else assert_x(y)",
    "(z := 1) and assert_x(y)",
    "g(lambda: sys.exit())/assert x",
    "g([sys.exit() for i in y])/assert x",
];

#[test]
fn what_python_computes_only_under_a_constant_is_known() {
    each(NOT_COMPUTED, &NONE_LEFT, python);
    each(COMPUTED, &NONE, python);
}

/// What stands behind a Python block that no run leaves at its end.
const BEHIND_THE_END: &[&str] = &[
    "while True:/    return/assert x",
    "while True:/    g()/assert x",
    "while 1:/    g()/else:/    assert x",
    "while 1:/    if y:/        continue/assert x",
    "while y:/    g()/else:/    return/assert x",
    "for i in y:/    g()/else:/    return/assert x",
    "try:/    return/except E:/    return/assert x",
    "try:/    g()/finally:/    return/assert x",
    "try:/    raise E/except E:/    return/else:/    assert x",
    "try:/    return/finally:/    g()/assert x",
    "match y:/    case 1:/        return/    case _:/        return/assert x",
    "match y:/    case 1 if False:/        assert x",
    "x = [return_ for return_ in y]/sys.exit()/assert x",
];

#[test]
fn what_stands_behind_the_end_of_a_python_block_is_known() {
    each(BEHIND_THE_END, &NONE_LEFT, python);
    each(
        &[
            "while True:/    if y:/        break/assert x",
            "while True:/    break/else:/    return/assert x",
            "for i in y:/    return/assert x",
            "for i in y:/    break/else:/    return/assert x",
            "try:/    return g()/except E:/    pass/assert x",
            "try:/    return/finally:/    assert x",
            "try:/    raise E/except E:/    assert x",
            "try:/    raise E/except E:/    return/finally:/    assert x",
            "match y:/    case 1:/        return/assert x",
            "match y:/    case 1:/        return/    case z if z:/        return/assert x",
            "class C:/    return_ = 1/assert x",
        ],
        &NONE,
        python,
    );
}

/// It is off as a whole, so what it asserts is not counted as lost once more.
#[test]
fn a_test_gives_itself_up_if_each_way_through_it_does() {
    let off = ["test_ignored a"];
    each(
        &[
            "pytest.skip()/assert x",
            "assert x/pytest.skip()",
            "if y:/    self.skipTest()/else:/    raise E/assert x",
            "if 1:/    pytest.skip()/assert x",
            "y = pytest.skip()/assert x",
            "try:/    pytest.skip()/finally:/    g()/assert x",
            "if y:/    raise E/pytest.skip()/assert x",
        ]
        .map(|body| body.replace("raise E", "raise SkipTest"))
        .each_ref()
        .map(String::as_str),
        &off,
        python,
    );
    // Some runs end without a skip, and those do not get to the assertion either.
    each(
        &[
            "if y:/    return/pytest.skip()/assert x",
            "return/pytest.skip()/assert x",
            "try:/    pytest.skip()/finally:/    return/assert x",
        ],
        &NONE_LEFT,
        python,
    );
    each(
        &[
            "if y:/    pytest.skip()/assert x",
            "y and pytest.skip()/assert x",
            "try:/    pytest.skip()/except E:/    pass/assert x",
        ],
        &NONE,
        python,
    );
}

/// A helper is no test, so what it no longer gets to is lost for those who call it.
#[test]
fn a_helper_that_gives_up_has_lost_what_stands_behind() {
    let helper = |body: &str| format!("def check():\n    {body}\n\ndef test_a():\n    check()\n");
    let old = helper("assert x\n    assert y");
    for (body, count) in [
        ("pytest.skip()\n    assert x\n    assert y", 0),
        ("assert x\n    pytest.skip()\n    assert y", 1),
    ] {
        assert_eq!(
            edited("test_a.py", &old, &helper(body)),
            [format!(
                "fewer_assertions check test_a.py:1 new 2->{count} assertions"
            )],
            "{body}"
        );
    }
    let behind = "assert x\n    assert y\n    pytest.skip()";
    assert_eq!(edited("test_a.py", &old, &helper(behind)), NONE);
}
