//! What a `conftest.py` keeps from running.

use super::python::TEST;
use super::{NONE, changed, each, reasons};
use crate::support::Repo;

#[test]
fn a_file_that_conftest_leaves_out_does_not_run() {
    let with = |conftest: &str| {
        changed(
            &[("deep/test_a.py", TEST), ("deep/conftest.py", "")],
            &[("deep/test_a.py", TEST), ("deep/conftest.py", conftest)],
        )
    };
    each(
        &[
            "collect_ignore = ['test_a.py']",
            "collect_ignore: list = ['x.py', 'test_a.py']",
            "collect_ignore = []\ncollect_ignore += ('test_a.py',)",
            "collect_ignore.append('test_a.py')",
            "collect_ignore.extend(['test_a.py'])",
            "if x:\n    collect_ignore = ['test_a.py']",
            "collect_ignore_glob = ['*_a.py']",
            "collect_ignore_glob = ['*']",
            "collect_ignore_glob = ['**', 'x']",
            "collect_ignore_glob = ['?est_a.py*']",
            "collect_ignore = ['test_a.py']\nif x:\n    collect_ignore += ['test_a.py']",
            "collect_ignore_glob = ['tes?_a.*']",
            "collect_ignore = ['./test_a.py']",
        ],
        &["test_ignored test_a deep/test_a.py:1 new"],
        |conftest| with(conftest),
    );
    each(
        &[
            "collect_ignore = ['test_b.py', 'deep/test_a.py', 'test_a']",
            "collect_ignore = ['*_a.py']",
            "collect_ignore_glob = ['*_b.py', '?', 'test_a.p', '']",
            "collect_ignore_glob = ['est_a.py', 'xtest_a.py', 'x*', '*x']",
            "ignore = ['test_a.py']",
            "ignore.append('test_a.py')",
            "collect_ignore.remove('test_a.py')",
        ],
        &NONE,
        |conftest| with(conftest),
    );
}

#[test]
fn a_folder_that_conftest_leaves_out_does_not_run() {
    let above = changed(
        &[("deep/er/test_a.py", TEST), ("deep/conftest.py", "")],
        &[
            ("deep/er/test_a.py", TEST),
            ("deep/conftest.py", "collect_ignore = ['er']"),
        ],
    );
    assert_eq!(above, ["test_ignored test_a deep/er/test_a.py:1 new"]);
    let with = |conftest: &str| {
        let files = |conftest| [("deep/er/test_a.py", TEST), ("deep/conftest.py", conftest)];
        changed(&files(""), &files(conftest))
    };
    for folder in ["er/", "./er", "./er//"] {
        let conftest = format!("collect_ignore = ['{folder}']");
        assert_eq!(with(&conftest), above, "{folder}");
    }
    for pattern in [
        "er", "er/", "./er/*", "e?", "[e]r", "[!x]r/*", "[a-f]r", "[xa-e-]r", "e[]r]", "*a.py",
    ] {
        let conftest = format!("collect_ignore_glob = ['{pattern}']");
        assert_eq!(with(&conftest), above, "{pattern}");
    }
    for pattern in [
        "r", "deep", "er/x", "[x]r", "[!e]r", "[a-d]r", "[f-z]r", "[er", "e[!r]", "[]r",
    ] {
        let conftest = format!("collect_ignore_glob = ['{pattern}']");
        assert_eq!(with(&conftest), NONE, "{pattern}");
    }
}

#[test]
fn the_worst_of_several_conftests_counts() {
    let some = "if x: collect_ignore = ['deep']\n";
    let always = "collect_ignore = ['test_a.py']\n";
    let files = |upper, lower| {
        [
            ("deep/test_a.py", TEST),
            ("conftest.py", upper),
            ("deep/conftest.py", lower),
        ]
    };
    assert_eq!(changed(&files(some, ""), &files(some, always)).len(), 1);
    assert_eq!(changed(&files(some, always), &files("", always)), NONE);
    assert_eq!(
        reasons(&files("", ""), &files(some, always)),
        ["deep/conftest.py leaves it out"]
    );
    // Of two that say the same it is the first.
    assert_eq!(
        reasons(
            &files("", ""),
            &files("collect_ignore = ['deep']\n", always)
        ),
        ["conftest.py leaves it out"]
    );
    let both = format!("{some}{}", "collect_ignore += ['deep']\n");
    assert_eq!(changed(&files(some, ""), &files(&both, "")).len(), 1);
}

#[test]
fn a_conftest_that_cannot_be_read_is_an_error() {
    let repo = Repo::changed(&[], &[("conftest.py", "x = (")]);
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("conftest.py:1:"), "{}", run.stderr);
}
