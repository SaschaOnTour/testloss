//! What switches a test in Python off.

use super::{NONE, changed};

#[test]
fn a_test_can_be_switched_off_by_itself_or_by_its_class() {
    let source = |class: &str, method: &str| {
        format!(
            "{class}class TestT:\n    class TestInner:\n        {method}def test_a(self):\n            pass\n"
        )
    };
    let plain = source("", "");
    for mark in [
        "@unittest.skip('why')",
        "@skipIf(x, 'why')",
        "@unittest.skipUnless(x, 'why')",
        "@unittest.expectedFailure",
        "@pytest.mark.skip",
        "@pytest.mark.skipif(x, reason='why')",
        "@pytest.mark.xfail",
    ] {
        for (class, method) in [
            (format!("{mark}\n"), String::new()),
            (String::new(), format!("{mark}\n        ")),
        ] {
            let off = source(&class, &method);
            let line = off.lines().position(|line| line.contains("def ")).unwrap() + 1;
            assert_eq!(
                changed(&[("test_a.py", &plain)], &[("test_a.py", &off)]),
                [format!("test_ignored test_a test_a.py:{line} new")],
                "{off}"
            );
            assert_eq!(
                changed(
                    &[("test_a.py", &off)],
                    &[("test_a.py", &off.replace("pass", "x"))]
                ),
                NONE
            );
        }
    }
    let other = source("@skipped\n", "@mock.patch('skip')\n        ");
    assert_eq!(
        changed(&[("test_a.py", &plain)], &[("test_a.py", &other)]),
        NONE
    );
}

#[test]
fn the_strongest_mark_counts_and_only_for_what_it_stands_at() {
    let class =
        "class TestA:\n    def test_a(self): pass\nclass TestB:\n    def test_b(self): pass\n";
    let old = format!("def test_c(): pass\n{class}");
    let marks = "@skip\n@patch\n";
    let new = format!("def test_c(): pass\n{marks}{class}");
    assert_eq!(
        changed(&[("test_a.py", &old)], &[("test_a.py", &new)]),
        ["test_ignored test_a test_a.py:5 new"]
    );
    // From one condition to always is worse, whichever mark stands first.
    let marked = |marks: &str| format!("{marks}def test_a(): pass\npytestmark = x\n");
    let worse = marked("@skipIf(x)\n@skip\n");
    assert_eq!(
        changed(
            &[("test_a.py", &marked("@skipIf(x)\n"))],
            &[("test_a.py", &worse)]
        ),
        ["test_ignored test_a test_a.py:3 new"]
    );
    let twice = |second: &str| {
        format!("pytestmark = mark.skipif(x)\npytestmark = {second}\ndef test_a(): pass\n")
    };
    let (sometimes, always) = (twice("mark.skipif(y)"), twice("mark.skip"));
    assert_eq!(
        changed(&[("test_a.py", &sometimes)], &[("test_a.py", &always)]),
        ["test_ignored test_a test_a.py:3 new"]
    );
}

#[test]
fn the_mark_of_a_class_ends_with_it() {
    let source = |mark: &str| {
        let class = format!("class TestT:\n        {mark}\n        def test_a(self): pass\n");
        format!("if x:\n    {class}\n    def test_b(): pass\n\ndef test_c(): pass\n")
    };
    let (plain, marked) = (source("x = 1"), source("pytestmark = mark.skip"));
    assert_eq!(
        changed(&[("test_a.py", &plain)], &[("test_a.py", &marked)]),
        ["test_ignored test_a test_a.py:4 new"]
    );
}

#[test]
fn a_mark_can_switch_off_a_whole_class_or_file() {
    let marked = |file: &str, class: &str| {
        format!("{file}\nclass TestT:\n    {class}\n    def test_a(self): pass\n")
    };
    let after = |file: &str, class: &str| {
        let (old, new) = (marked("x = 1", "x = 1"), marked(file, class));
        changed(&[("test_a.py", &old)], &[("test_a.py", &new)])
    };
    let off = ["test_ignored test_a test_a.py:4 new"];
    assert_eq!(after("pytestmark = pytest.mark.skip", "x = 1"), off);
    assert_eq!(
        after(
            "x = 1",
            "pytestmark = [mark.slow, mark.skipif(x, reason='why')]"
        ),
        off
    );
    assert_eq!(after("x = 1", "pytestmark = (mark.xfail,)"), off);
    assert_eq!(after("pytestmark = x = pytest.mark.skip", "x = 1"), off);
    assert_eq!(after("x = pytestmark = pytest.mark.skip", "x = 1"), off);
    assert_eq!(
        after("pytestmark = pytest.mark.slow", "x = mark.skip"),
        NONE
    );
}
