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
            // The name means something else in the end.
            "class TestA(Base): pass\nTestA = None",
            "class TestA(Base): pass\ndel TestA",
            "class TestA(Base): pass\nclass TestA: pass",
            "class TestA(Base): pass\n@pytest.mark.skip\nclass TestA(Base): pass",
            "class TestA(Base):\n    if True: test_a = None",
            // The first base goes before the second with all that it has from others.
            "class Other:\n    test_a = None\nclass TestA(Other, Base): pass",
            "class Off(Base):\n    __test__ = False\nclass Mid(Off): pass\nclass On:\n    __test__ = True\nclass TestA(Mid, On): pass",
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
            "class TestA(Base): pass\nclass TestB(TestA): pass\nTestA = None",
            "class TestA(Base):\n    if False: test_a = None",
            "class TestA(Base):\n    test_a: object",
            "class TestA(Base):\n    test_a = None\n    del test_a",
            "class TestA(Base):\n    test_a = Base.test_a",
            "class Mid(Base): pass\nclass Other:\n    test_a = None\nclass TestA(Mid, Other): pass",
        ],
        &NONE,
        run_by,
    );
}

/// Another class of the file goes on with what stands in it.
#[test]
fn a_class_whose_name_is_taken_runs_in_those_made_of_it() {
    let source = |more: &str| {
        format!(
            "class TestA:\n    def test_a(self):\n        assert x\nclass TestB(TestA): pass\n{more}"
        )
    };
    let taken = edited("test_a.py", &source(""), &source("TestA = None\n"));
    assert_eq!(taken, NONE);
    let both = edited(
        "test_a.py",
        &source(""),
        &source("TestA = None\nTestB = None\n"),
    );
    assert_eq!(both, ["test_ignored test_a test_a.py:2 new"]);
}

/// A base that two others share comes behind both of them.
#[test]
fn a_shared_base_is_asked_last() {
    let source = |bases: &str| {
        let top = "class Top:\n    test_a = None\n";
        let base = "class Base(Top):\n    def test_a(self):\n        assert x\n";
        format!("{top}{base}class Left(Top): pass\nclass TestA({bases}): pass\n")
    };
    let after = |bases| edited("test_a.py", &source("Base"), &source(bases));
    assert_eq!(after("Left, Base"), NONE);
    assert_eq!(after("Left"), ["test_ignored test_a test_a.py:4 new"]);
}
