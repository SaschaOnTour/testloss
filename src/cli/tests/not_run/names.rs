//! What a name means where a Python test is defined, and which mark counts in the end (INV-13).

use super::python::TEST;
use super::{NONE, changed, each, edited};

const KINDS: [&str; 1] = ["test_ignored"];

/// What kind of finding each is if the test stands in this frame, where a `*` stands for it.
fn kinds(frame: &str) -> Vec<String> {
    kinds_of(&edited("test_a.py", TEST, &frame.replace('*', TEST)))
}

fn kinds_of(findings: &[String]) -> Vec<String> {
    let kinds = findings
        .iter()
        .filter_map(|finding| finding.split(' ').next());
    kinds.map(str::to_owned).collect()
}

#[test]
fn a_skipif_holds_if_one_of_its_conditions_does() {
    let skipif = |conditions: &str| {
        kinds(&format!(
            "import pytest\n@pytest.mark.skipif({conditions})\n*"
        ))
    };
    each(
        &[
            "False, True, reason='x'",
            "True, False, reason='x'",
            "False, sys.platform == 'x', reason='x'",
            "True, reason='x'",
        ],
        &KINDS,
        skipif,
    );
    each(
        &["False, reason='x'", "False, False, reason='x'"],
        &NONE,
        skipif,
    );
}

#[test]
fn a_name_means_what_was_last_given_it_above_the_test() {
    each(
        &[
            "import pytest\noff = pytest.mark.skip(reason='x')\n@off\n*off = lambda f: f\n",
            "import pytest\noff = lambda f: f\noff = pytest.mark.skip\n@off\n*",
            "from pytest import mark as m\n@m.skip\n*",
            "import pytest as p\nif x:\n    off = p.mark.skip\nelse:\n    off = p.mark.skip\n@off\n*",
        ],
        &KINDS,
        kinds,
    );
    each(
        &[
            "def skip(f): return f\n@skip\n*",
            "import pytest\noff = pytest.mark.skip\noff = lambda f: f\n@off\n*",
            "class pytest:\n    class mark:\n        skip = staticmethod(lambda f: f)\n@pytest.mark.skip\n*",
            "import pytest\ndef g():\n    off = pytest.mark.skip\noff = g\n@off\n*",
            "from tools import skip as off\n@off\n*",
        ],
        &NONE,
        kinds,
    );
}

#[test]
fn a_class_has_names_of_its_own() {
    let old = "class TestA:\n    def test_a(self): assert f()\n";
    let with = |above: &str| {
        let new = old.replace("    def", &format!("    {above}\n    def"));
        kinds_of(&edited("test_a.py", old, &new))
    };
    let imported = "from unittest import skip as off\n    @off('x')";
    assert_eq!(with(imported), KINDS);
    assert_eq!(with("off = lambda f: f\n    @off"), NONE);
    // What a class calls so is not known outside it.
    let apart = format!(
        "def off(f): return f\nclass B:\n    from unittest import skip as off\n@off\n{TEST}"
    );
    assert_eq!(kinds(&apart), NONE);
}

#[test]
fn the_last_word_on_whether_something_is_a_test_counts() {
    each(
        &[
            "*test_a.__test__ = False\n",
            "*test_a.__test__ = True\ntest_a.__test__ = False\n",
            "__test__ = True\n*__test__ = False\n",
        ],
        &KINDS,
        kinds,
    );
    each(
        &[
            "*test_a.__test__ = False\ntest_a.__test__ = True\n",
            "__test__ = False\n*__test__ = True\n",
            "import pytest\npytestmark = pytest.mark.skip\n*pytestmark = []\n",
        ],
        &NONE,
        kinds,
    );
}

/// What is said only under a condition holds sometimes, unless it was so before.
#[test]
fn a_word_under_a_condition_counts_in_some_runs() {
    let off = "import pytest\nif x:\n    pytestmark = pytest.mark.skip\n*";
    each(
        &[
            off,
            "if x:\n    __test__ = False\n*",
            "__test__ = False\nif x:\n    __test__ = True\n*",
        ],
        &KINDS,
        kinds,
    );
    assert_eq!(kinds("if x:\n    __test__ = True\n*"), NONE);
    let some = off.replace('*', TEST);
    let and_then = |later: &str| {
        let new =
            format!("import pytest\npytestmark = pytest.mark.skip\nif x:\n    {later}\n{TEST}");
        kinds_of(&edited("test_a.py", &some, &new))
    };
    assert_eq!(and_then("pytestmark = pytest.mark.skip"), KINDS);
    assert_eq!(and_then("pytestmark = []"), NONE);
}

#[test]
fn a_skip_that_is_never_reached_says_nothing() {
    let skip = "pytest.skip('x', allow_module_level=True)";
    for (frame, expected) in [
        (format!("import pytest\nif False: {skip}\n*"), &NONE[..]),
        (
            format!("import pytest\nif True: pass\nelse: {skip}\n*"),
            &NONE[..],
        ),
        (format!("import pytest\nwhile False: {skip}\n*"), &NONE[..]),
        (format!("import pytest\ndef g(): {skip}\n*"), &NONE[..]),
        (format!("import pytest\nif True: {skip}\n*"), &KINDS[..]),
        (format!("import pytest\nif x: {skip}\n*"), &KINDS[..]),
    ] {
        assert_eq!(kinds(&frame), expected, "{frame}");
    }
}

#[test]
fn a_later_list_in_a_conftest_takes_the_place_of_the_one_before() {
    let with = |conftest: &str| {
        kinds_of(&changed(
            &[("test_a.py", TEST), ("conftest.py", "")],
            &[("test_a.py", TEST), ("conftest.py", conftest)],
        ))
    };
    let off = "collect_ignore = ['test_a.py']\n";
    assert_eq!(
        with(&format!("{off}if x:\n    collect_ignore = []\n")),
        KINDS
    );
    assert_eq!(with(off), KINDS);
    assert_eq!(with(&format!("{off}collect_ignore = []\n")), NONE);
    assert_eq!(with(&format!("collect_ignore = []\n{off}")), KINDS);
    assert_eq!(with(&format!("{off}collect_ignore += ['b.py']\n")), KINDS);
    assert_eq!(
        with(&format!("{off}collect_ignore.append('b.py')\n")),
        KINDS
    );
}

/// What may have been left out before is no news if it may be left out now.
#[test]
fn a_list_that_only_some_runs_make_counts_as_one_that_some_runs_take_back() {
    let in_some = "if x:\n    collect_ignore = ['test_a.py']\n";
    let not_in_some = "collect_ignore = ['test_a.py']\nif x:\n    collect_ignore = []\n";
    let with = |conftest| [("test_a.py", TEST), ("conftest.py", conftest)];
    assert_eq!(changed(&with(in_some), &with(not_in_some)), NONE);
}
