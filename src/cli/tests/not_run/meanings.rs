//! What a Python name means behind each kind of statement, and within those that bind names of their own
//! (INV-13).

use super::python::TEST;
use super::{NONE, each, edited};

const IGNORED: [&str; 1] = ["test_ignored"];

fn kinds(findings: &[String]) -> Vec<String> {
    let kinds = findings.iter().filter_map(|one| one.split(' ').next());
    kinds.map(str::to_owned).collect()
}

/// Whether `@off` switches the test off behind this, where `skip` and `other` are what a name can mean.
fn behind(before: &str) -> Vec<String> {
    let new = format!("import pytest\nskip = pytest.mark.skip\n{before}\n@off\n{TEST}");
    kinds(&edited("test_a.py", TEST, &new))
}

/// Behind these `off` is `skip` in some run at least.
const CAN_BE_SKIP: &[&str] = &[
    "off = skip",
    "off: object = skip",
    "off, y = skip, 1",
    "if y:\n    off = skip",
    "off = other\nif y:\n    off = skip",
    "off = skip\nif y:\n    off = other",
    "off = skip\nif False:\n    off = other",
    "off = skip\nif False:\n    off = other\nelif y:\n    off = other",
    "off = other\nif y:\n    pass\nelse:\n    off = skip",
    "off = other\nif False:\n    pass\nelse:\n    off = skip",
    "off = other\nwhile y:\n    off = skip",
    "off = skip\nwhile y:\n    off = other",
    "off = other\nwhile y:\n    pass\nelse:\n    off = skip",
    "off = other\nfor u in y:\n    off = skip",
    "off = skip\nfor u in y:\n    off = other",
    "off = other\nfor u in y:\n    pass\nelse:\n    off = skip",
    "off = other\nwith y:\n    off = skip",
    "off = other\ntry:\n    off = skip\nexcept E:\n    off = other",
    "off = other\ntry:\n    pass\nexcept E:\n    off = skip",
    "off = other\ntry:\n    pass\nexcept E:\n    pass\nelse:\n    off = skip",
    "off = other\ntry:\n    off = other\nfinally:\n    off = skip",
    "off = skip\ntry:\n    off = other\nexcept E:\n    pass",
    "off = other\nmatch y:\n    case 1:\n        off = skip",
    "off = skip\nmatch y:\n    case 1:\n        off = other",
    "off = skip\nmatch y:\n    case off:\n        pass",
    // What these bind they bind for themselves.
    "off = skip\n[off for off in y]",
    "off = skip\nz = lambda off: off",
    "off = skip\ndef z():\n    off = other",
    "off = skip\nclass Z:\n    off = other",
];

#[test]
fn a_name_means_what_the_statement_before_it_gave_it() {
    each(CAN_BE_SKIP, &IGNORED, behind);
}

/// Behind these it never is.
const IS_NEVER_SKIP: &[&str] = &[
    "off = skip\noff = other",
    "off = skip\noff: object = other",
    "off = skip\nif y:\n    off = other\nelse:\n    off = other",
    "off = skip\nif True:\n    off = other",
    "off = skip\nif y:\n    off = other\nelif True:\n    off = other",
    "off = other\nif False:\n    off = skip",
    "off = other\nif True:\n    pass\nelse:\n    off = skip",
    "off = other\nif True:\n    pass\nelif y:\n    off = skip",
    "off = other\nif True:\n    pass\nelif y:\n    pass\nelse:\n    off = skip",
    "off = other\nif True:\n    pass\nelif True:\n    pass\nelse:\n    off = skip",
    "off = other\nmatch y:\n    case skip:\n        off = skip",
    "off = skip\nif (off := y):\n    pass",
    "off = skip\nwhile (off := y):\n    pass",
    "off = skip\nfor off in y:\n    pass",
    "off = skip\nfor u in (off := y):\n    pass",
    "off = skip\nwith y as off:\n    pass",
    "off = skip\nwith (off := y):\n    pass",
    "off = skip\nwith y:\n    off = other",
    "off = skip\ntry:\n    off = other\nexcept E:\n    off = other",
    "off = skip\ntry:\n    off = other\nexcept E as off:\n    pass",
    "off = skip\ntry:\n    pass\nfinally:\n    off = other",
    "off = skip\nmatch (off := y):\n    case 1:\n        pass",
    "off = skip\nmatch y:\n    case 1:\n        off = skip\noff = other",
    "off = skip\ndef off(f): return f",
    "off = skip\nclass off: pass",
];

#[test]
fn a_name_that_every_way_gives_something_else_means_that() {
    each(IS_NEVER_SKIP, &NONE, behind);
}

/// Of two known meanings the one from further down counts.
#[test]
fn of_two_known_meanings_the_later_counts() {
    let slow_then = |frame: &str| {
        let new = frame
            .replace('1', "off = pytest.mark.slow")
            .replace('2', "off = skip");
        behind(&new)
    };
    let then_slow = |frame: &str| {
        let new = frame
            .replace('1', "off = skip")
            .replace('2', "off = pytest.mark.slow");
        behind(&new)
    };
    let frames = [
        "1\nif y:\n    2",
        "if y:\n    1\nelse:\n    2",
        "1\nwhile y:\n    2",
        "1\nfor u in y:\n    2",
        "while y:\n    1\nelse:\n    2",
        "1\ntry:\n    2\nexcept E:\n    pass",
        "try:\n    1\nexcept E:\n    2",
        "1\nmatch y:\n    case z:\n        2",
    ];
    each(&frames, &IGNORED, slow_then);
    each(&frames, &NONE, then_slow);
}

#[test]
fn a_mark_counts_from_wherever_it_comes() {
    each(
        &[
            "off = unittest.skip('y')",
            "import unittest.mock\noff = unittest.skip('y')",
            "import tools\noff = tools.skip('y')\n@tools.skip('z')",
            "if y:\n    import tools\noff = other\n@tools.skip('z')",
            "from tools import *\noff = skipIf(y, 'z')",
            "from tools import skipif\noff = other\n@skipif(y)",
            "off = other\n@unittest.skipIf()",
        ],
        &IGNORED,
        behind,
    );
}

/// A call of `raises` in the test, which counts as an assertion if it is the one of `pytest`.
fn counted(body: &str) -> Vec<String> {
    let test = |body: &str| format!("from pytest import raises\ndef test_a():\n    {body}\n");
    kinds(&edited("test_a.py", &test("raises(E)"), &test(body)))
}

/// Here `raises` is not the one of `pytest`.
const ANOTHER_RAISES: &[&str] = &[
    "[raises(E) for raises in y]",
    "{raises(E) for raises in y}",
    "{raises(E): 1 for raises in y}",
    "list(raises(E) for raises in y)",
    "[raises(E) for raises, u in y]",
    "lambda raises: raises(E)",
    "match y:\n        case raises:\n            raises(E)",
    // A name that a function binds anywhere is its own in all of it.
    "raises(E)\n    def raises(): pass",
    "raises(E)\n    class raises: pass",
    "raises(E)\n    import raises",
    "raises(E)\n    from y import raises",
    "raises(E)\n    raises = y",
];

/// Here it is.
const THE_SAME_RAISES: &[&str] = &[
    "[raises(E) for u in y]",
    "{raises(E) for u in y}",
    "{raises(E): 1 for u in y}",
    "list(raises(E) for u in y)",
    "lambda u: raises(E)",
    "while raises(E): pass",
    "match y:\n        case 1:\n            raises(E)",
    "global raises\n    raises(E)\n    raises = y",
];

#[test]
fn what_binds_names_for_itself_alone_hides_the_one_outside() {
    each(ANOTHER_RAISES, &["fewer_assertions"], counted);
    each(THE_SAME_RAISES, &NONE, counted);
}

/// Only what `pytest` has comes with all it has, and only a mark is still one when it has been called.
#[test]
fn a_call_counts_once_and_only_if_it_is_known() {
    let count = |head: &str, body: &str| {
        let old = "import pytest\ndef test_a():\n    assert x; assert y; assert z\n";
        let new = format!("{head}\ndef test_a():\n    {body}\n");
        edited("test_a.py", old, &new)
    };
    let left = |count: usize| {
        [format!(
            "fewer_assertions test_a test_a.py:2 new 3->{count} assertions"
        )]
    };
    assert_eq!(count("from pytest import *", "raises(E)"), left(1));
    assert_eq!(count("from tools import *", "raises(E)"), left(0));
    assert_eq!(
        count("import pytest", "y = pytest.raises(E); f(y)"),
        left(1)
    );
}

#[test]
fn a_name_of_the_function_around_is_not_bound_anew() {
    let test = |before: &str| {
        format!(
            "def test_a():\n    from pytest import raises\n    def check():\n{before}        raises(E)\n        raises = y\n"
        )
    };
    let outer = test("        nonlocal raises\n");
    assert_eq!(
        kinds(&edited("test_a.py", &outer, &test(""))),
        ["fewer_assertions"]
    );
    assert_eq!(edited("test_a.py", &test(""), &outer), NONE);
}

#[test]
fn what_a_file_says_in_a_block_counts_in_some_runs() {
    let after = |said: &str| {
        let new = format!("import pytest\n{said}\n{TEST}");
        kinds(&edited("test_a.py", TEST, &new))
    };
    each(
        &[
            "with y:\n    pytestmark = pytest.mark.skip",
            "for u in y:\n    pytestmark = pytest.mark.skip",
            "for u in y:\n    pass\nelse:\n    pytestmark = pytest.mark.skip",
            "while y:\n    pytestmark = pytest.mark.skip",
            "while y:\n    pass\nelse:\n    pytestmark = pytest.mark.skip",
            "match y:\n    case 1:\n        pytestmark = pytest.mark.skip",
            "y: object = pytest.skip('z', allow_module_level=True)",
            "raise ValueError()",
            "class B:\n    raise ValueError()",
        ],
        &IGNORED,
        after,
    );
    assert_eq!(after("y().__test__ = False"), NONE);
}
