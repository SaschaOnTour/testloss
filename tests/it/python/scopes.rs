//! What a name means is decided by the scope it stands in.

use super::super::not_run::{NONE, each, edited};

const FILE: &str = "test_a.py";
const LOST: &str = "fewer_assertions test_a test_a.py:4 new 1->0 assertions";

fn raises(before: &str, parameter: &str, inside: &str, behind: &str) -> String {
    format!(
        "{before}\n\n\ndef test_a({parameter}):\n    {inside}\n    with raises(E):\n        f()\n{behind}\n"
    )
}

#[test]
fn a_name_from_elsewhere_counts_only_in_its_own_scope() {
    let import = "from pytest import raises";
    let old = raises(import, "", "x()", "");
    for behind in [
        "class Fake:\n    def raises(self): pass",
        "def test_b():\n    from lib import raises\n    x()",
        "def test_b():\n    def raises(): pass\n    x()",
        "def test_b(raises):\n    x()",
        "def test_b():\n    raises = 1\n    x()",
        "x = [raises for raises in y]",
        "x = lambda raises: raises",
    ] {
        assert_eq!(
            edited(FILE, &old, &raises(import, "", "x()", behind)),
            NONE,
            "{behind}"
        );
    }
}

#[test]
fn a_name_that_its_function_has_from_elsewhere_has_no_known_meaning() {
    let import = "from pytest import raises";
    let old = raises(import, "", "x()", "");
    each(
        &[
            "from lib import raises",
            "raises = x()",
            "def raises(e): pass",
            "class raises: pass",
            "for raises in x(): pass",
            "with x() as raises: pass",
            "x(raises := 1)",
            "try: x()\n    except E as raises: pass",
            "try: x()\n    except E: raises = x()",
            "match x():\n        case [1, *raises]: pass",
            "match x():\n        case {1: 2, **raises}: pass",
            "match x():\n        case 1 as raises: pass",
        ],
        &[LOST],
        |inside| edited(FILE, &old, &raises(import, "", inside, "")),
    );
    assert_eq!(
        edited(FILE, &old, &raises(import, "raises", "x()", "")),
        [LOST]
    );
    assert_eq!(
        edited(FILE, &old, &raises(import, "*, raises=1", "x()", "")),
        [LOST]
    );
    assert_eq!(
        edited(FILE, &old, &raises("from lib import raises", "", "x()", "")),
        [LOST]
    );
}

#[test]
fn a_known_meaning_is_found_in_each_way_to_give_one() {
    let old = raises("from pytest import raises", "", "x()", "");
    each(
        &[
            "from pytest import *",
            "import pytest; raises = pytest.raises",
            "import pytest; warns, raises = pytest.warns, pytest.raises",
            "try: from pytest import raises\nexcept E: from lib import raises",
            "try: from pytest import raises\nexcept E: raises = None",
        ],
        &NONE,
        |import| edited(FILE, &old, &raises(import, "", "x()", "")),
    );
    let inside = "from pytest import raises";
    assert_eq!(edited(FILE, &old, &raises("", "", inside, "")), NONE);
}

/// What a comprehension or a `lambda` binds is unknown outside it.
#[test]
fn a_name_that_an_expression_binds_for_itself_keeps_its_meaning_outside() {
    let import = "from pytest import raises";
    let old = raises(import, "", "x()", "");
    each(
        &[
            "x([raises for raises in y])",
            "x({raises for raises in y})",
            "x({raises: 1 for raises in y})",
            "x(raises for raises in y)",
            "x(lambda raises: raises)",
        ],
        &NONE,
        |inside| edited(FILE, &old, &raises(import, "", inside, "")),
    );
}

#[test]
fn the_exit_of_python_ends_a_test_and_another_one_does_not() {
    let test = |parameter: &str, inside: &str| {
        format!("def test_a({parameter}):\n    {inside}\n    assert f() == 1\n")
    };
    let lost = ["fewer_assertions test_a test_a.py:1 new 1->0 assertions"];
    let old = test("", "x()");
    for (parameter, inside, findings) in [
        ("", "exit()", &lost[..]),
        ("", "quit(1)", &lost),
        ("exit", "exit()", &[]),
        ("*exit", "exit()", &[]),
        ("", "exit = x()\n    exit()", &[]),
        ("exit=x()", "exit()", &[]),
    ] {
        assert_eq!(
            edited(FILE, &old, &test(parameter, inside)),
            findings,
            "{parameter} {inside}"
        );
    }
}
