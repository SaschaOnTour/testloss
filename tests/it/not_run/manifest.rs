//! What `Cargo.toml` says about the files that `cargo test` builds.

use super::targets::{PACKAGE, TEST};
use super::{NONE, changed, reasons};
use crate::support::Repo;

fn manifest(entries: &str) -> String {
    format!("[package]\nname = \"x\"\n{entries}")
}

#[test]
fn a_target_that_the_manifest_switches_off_does_not_run() {
    let plain = manifest("");
    for (entries, file, because) in [
        (
            "autotests = false\n",
            "tests/t.rs",
            "Cargo.toml sets autotests = false and does not name this file",
        ),
        (
            "autotests = false\n",
            "tests/t/main.rs",
            "Cargo.toml sets autotests = false and does not name this file",
        ),
        (
            "[lib]\ntest = false\n",
            "src/lib.rs",
            "Cargo.toml sets test = false for this target",
        ),
        (
            "[[bin]]\nname = \"x\"\ntest = false\n",
            "src/main.rs",
            "Cargo.toml sets test = false for this target",
        ),
        (
            "[[test]]\nname = \"t\"\nrequired-features = [\"f\"]\n",
            "tests/t.rs",
            "Cargo.toml sets required-features for this target",
        ),
        (
            "[[bin]]\nname = \"y\"\ntest = false\n",
            "src/bin/y.rs",
            "Cargo.toml sets test = false for this target",
        ),
        (
            "[[test]]\nname = \"t\"\npath = \"tests/t.rs\"\ntest = false\n",
            "tests/t.rs",
            "Cargo.toml sets test = false for this target",
        ),
    ] {
        let entries = manifest(entries);
        let before = [("Cargo.toml", plain.as_str()), (file, TEST)];
        let after = [("Cargo.toml", entries.as_str()), (file, TEST)];
        assert_eq!(
            changed(&before, &after),
            [format!("test_ignored a {file}:2 new")],
            "{entries}"
        );
        assert_eq!(reasons(&before, &after), [because], "{entries}");
    }
}

#[test]
fn a_target_that_the_manifest_names_runs() {
    for (entries, file) in [
        ("autotests = false\n[[test]]\nname = \"t\"\n", "tests/t.rs"),
        (
            "autotests = false\n[[test]]\nname = \"t\"\n",
            "tests/t/main.rs",
        ),
        (
            "autotests = false\n[[test]]\nname = \"all\"\npath = \"tests/t.rs\"\n",
            "tests/t.rs",
        ),
        ("autotests = false\n", "src/lib.rs"),
        (
            "[[test]]\nname = \"t\"\nrequired-features = []\n",
            "tests/t.rs",
        ),
        ("[[bin]]\nname = \"y\"\ntest = false\n", "src/main.rs"),
        ("[lib]\npath = \"src/other.rs\"\n", "src/other.rs"),
    ] {
        let entries = manifest(entries);
        let after = [("Cargo.toml", entries.as_str()), (file, TEST)];
        assert_eq!(changed(&[("src/lib.rs", TEST)], &after), NONE, "{entries}");
    }
}

#[test]
fn the_nearest_package_decides() {
    let workspace = ("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n");
    let files = |root| {
        [
            workspace,
            ("a/Cargo.toml", PACKAGE.1),
            ("a/src/lib.rs", root),
            ("a/src/t.rs", TEST),
        ]
    };
    assert_eq!(
        changed(&files("mod t;"), &files("")),
        ["test_ignored a a/src/t.rs:2 new"]
    );
    // No package, so nothing says what is built.
    let loose = |root| {
        [
            workspace,
            ("ab/lib.rs", root),
            ("ab/t.rs", TEST),
            ("a/Cargo.toml", PACKAGE.1),
        ]
    };
    assert_eq!(changed(&loose("mod t;"), &loose("")), NONE);
    let inner = |root| {
        [
            PACKAGE,
            ("a/Cargo.toml", PACKAGE.1),
            ("a/src/lib.rs", root),
            ("a/src/t.rs", TEST),
        ]
    };
    assert_eq!(changed(&inner("mod t;"), &inner("")).len(), 1);
}

#[test]
fn a_manifest_that_cannot_be_read_is_an_error_that_names_the_place() {
    let repo = Repo::changed(
        &[PACKAGE],
        &[
            ("a/Cargo.toml", "[package]\nname = \n"),
            ("b/Cargo.toml", "x = é"),
        ],
    );
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 2);
    for place in ["a/Cargo.toml:2:", "b/Cargo.toml:1:"] {
        assert!(run.stderr.contains(place), "{}", run.stderr);
    }
    repo.write("testloss.toml", "exclude = [\"a/**\", \"b/**\"]\n");
    assert_eq!(repo.run(&["--base", "HEAD"]).code, 0);
}

#[test]
fn a_manifest_that_is_no_text_is_an_error() {
    let repo = Repo::new(&[PACKAGE]);
    repo.write("Cargo.toml", b"# \xff");
    let run = repo.run(&["--base", "HEAD"]);
    assert!(run.stderr.contains("Cargo.toml:1:3: "), "{}", run.stderr);
}

#[test]
fn a_crate_can_begin_at_the_top_of_the_repository() {
    let entries = manifest("[lib]\npath = \"lib.rs\"\n");
    let files = |root| {
        [
            ("Cargo.toml", entries.as_str()),
            ("lib.rs", root),
            ("t.rs", TEST),
        ]
    };
    assert_eq!(
        changed(&files("mod t;"), &files("")),
        ["test_ignored a t.rs:2 new"]
    );
}
