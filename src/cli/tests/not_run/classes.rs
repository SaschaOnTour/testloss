//! What a Python class takes from the ones it has as a base, and which classes `pytest` collects (INV-13).

use super::{NONE, each, edited};

const IGNORED: [&str; 1] = ["test_ignored a test_a.py new"];

/// The findings if the two classes were a plain base and a class with the test before.
fn after(new: &str) -> Vec<String> {
    let old = "class TestBase:\n    y = 1\nclass TestA(TestBase):\n    def test_a(self):\n        assert x\n";
    let found = edited("test_a.py", old, new);
    // The line does not matter here.
    let found = found.iter().map(|one| {
        let (beginning, _) = one.split_once(" test_a.py").unwrap_or((one, ""));
        format!(
            "{} a test_a.py new",
            beginning.split(' ').next().unwrap_or_default()
        )
    });
    found.collect()
}

/// The class with the test, with this as its base.
fn with_base(base: &str) -> Vec<String> {
    after(&format!(
        "import pytest, unittest\n{base}\nclass TestA(TestBase):\n    def test_a(self):\n        assert x\n"
    ))
}

#[test]
fn what_switches_a_base_off_switches_off_what_is_made_of_it() {
    each(
        &[
            "class TestBase:\n    __test__ = False",
            "class TestBase:\n    pytestmark = pytest.mark.skip",
            "@pytest.mark.skip\nclass TestBase:\n    y = 1",
            "@unittest.skip('y')\nclass TestBase(unittest.TestCase):\n    y = 1",
            "class First:\n    pytestmark = [pytest.mark.skip]\nclass TestBase(First):\n    y = 1",
            "class First:\n    __test__ = False\nclass TestBase(First):\n    y = 1",
            "class One:\n    __test__ = False\nclass Two(One): pass\nclass TestBase(Two): pass",
        ],
        &IGNORED,
        with_base,
    );
    each(
        &[
            "class TestBase:\n    y = 1",
            "class TestBase(Elsewhere):\n    y = 1",
            "class First:\n    __test__ = False\nclass TestBase(First):\n    __test__ = True",
            "class TestBase(TestBase):\n    y = 1",
            "class Other:\n    pytestmark = pytest.mark.skip\nclass TestBase:\n    y = 1",
        ],
        &NONE,
        with_base,
    );
}

#[test]
fn a_class_that_says_it_holds_tests_does_whatever_its_base_says() {
    let own = |said: &str| {
        after(&format!(
            "class TestBase:\n    __test__ = False\nclass TestA(TestBase):\n    __test__ = {said}\n    def test_a(self):\n        assert x\n"
        ))
    };
    assert_eq!(own("True"), NONE);
    assert_eq!(own("False"), IGNORED);
    // What it says of those made of it is not for itself.
    let for_others = "class TestBase:\n    __test__ = False\nclass TestA(TestBase):\n    def __init_subclass__(cls): pass\n    def test_a(self):\n        assert x\n";
    assert_eq!(after(for_others), IGNORED);
}

/// `pytest` only warns of a class that it cannot make without arguments.
#[test]
fn a_class_with_a_constructor_is_not_collected() {
    each(
        &[
            "class TestBase:\n    def __init__(self): pass",
            "class TestBase:\n    def __new__(cls): pass",
            "@dataclass\nclass TestBase:\n    y = 1",
            "@dataclasses.dataclass(frozen=True)\nclass TestBase:\n    y = 1",
            "class First:\n    def __init__(self): pass\nclass TestBase(First):\n    y = 1",
        ],
        &IGNORED,
        with_base,
    );
    each(
        &[
            // One of `unittest` may have one, and of a class elsewhere it is not known what it is.
            "class TestBase(unittest.TestCase):\n    def __init__(self, name): pass",
            "class TestBase:\n    def setup_method(self): pass",
            "class TestBase(TestBase):\n    def __init__(self): pass",
            "@decorated\nclass TestBase:\n    y = 1",
        ],
        &NONE,
        with_base,
    );
}

/// A base that only another class of the file runs.
fn run_by(others: &str) -> Vec<String> {
    let source = |others: &str| {
        let base = "class Base:\n    def test_a(self):\n        assert x\n";
        format!("import pytest\n{base}{others}\n")
    };
    edited(
        "test_a.py",
        &source("class TestA(Base): pass"),
        &source(others),
    )
}

#[test]
fn a_test_runs_as_long_as_one_class_runs_it() {
    each(
        &[
            "@pytest.mark.skip\nclass TestA(Base): pass",
            "class TestA(Base):\n    __test__ = False",
            "class TestA(Base): pass\nTestA.__test__ = False",
            "class TestA(Base):\n    def __init__(self): pass",
            "class Renamed(Base): pass",
            // It has another thing of that name.
            "class TestA(Base):\n    test_a = None",
            "class Between(Base):\n    test_a = None\nclass TestA(Between): pass",
            "class Between(Base): pass\nclass Renamed(Between): pass",
            "",
        ],
        &["test_ignored test_a test_a.py:3 new"],
        run_by,
    );
    each(
        &[
            "class TestB(Base): pass",
            "class Between(Base): pass\nclass TestB(Between): pass",
            "@pytest.mark.skip\nclass TestA(Base): pass\nclass TestB(Base): pass",
            "class Renamed(Base, unittest.TestCase): pass",
        ],
        &NONE,
        run_by,
    );
}
