//! Where the crates of a package begin, as `Cargo.toml` names them.

use super::targets::TEST;
use super::{NONE, changed};

const PACKAGE: &str = "[package]\nname = \"x\"\n";

/// The findings if a package holding `files` gets these `entries` in its manifest.
fn with_entries(entries: &str, files: &[(&str, &str)]) -> Vec<String> {
    let manifest = format!("{PACKAGE}{entries}");
    let before = [&[("Cargo.toml", PACKAGE)], files].concat();
    let after = [&[("Cargo.toml", manifest.as_str())], files].concat();
    changed(&before, &after)
}

#[test]
fn a_file_that_cargo_no_longer_looks_for_does_not_run() {
    for (entries, file) in [
        ("autobins = false\n", "src/main.rs"),
        ("autobins = false\n", "src/bin/a.rs"),
        ("autoexamples = false\n", "examples/a.rs"),
        ("autobenches = false\n", "benches/a.rs"),
        ("autolib = false\n", "src/lib.rs"),
        ("[lib]\npath = \"src/other.rs\"\n", "src/lib.rs"),
        (
            "[lib]\nname = \"y\"\npath = \"src/other.rs\"\n",
            "src/lib.rs",
        ),
        (
            "[[bin]]\nname = \"x\"\npath = \"src/other.rs\"\n",
            "src/main.rs",
        ),
        (
            "[[bin]]\nname = \"a\"\npath = \"src/other.rs\"\n",
            "src/bin/a.rs",
        ),
        (
            "[[test]]\nname = \"a\"\npath = \"src/other.rs\"\n",
            "tests/a/main.rs",
        ),
    ] {
        assert_eq!(
            with_entries(entries, &[(file, TEST), ("src/other.rs", "")]),
            [format!("test_ignored a {file}:2 new")],
            "{entries}"
        );
    }
}

#[test]
fn a_file_that_cargo_still_looks_for_runs() {
    for (entries, file) in [
        ("autobins = false\n", "src/lib.rs"),
        ("autobins = false\n", "tests/a.rs"),
        ("autobins = false\n[[bin]]\nname = \"x\"\n", "src/main.rs"),
        ("autobins = false\n[[bin]]\nname = \"a\"\n", "src/bin/a.rs"),
        ("[lib]\nname = \"y\"\n", "src/lib.rs"),
        (
            "[[bin]]\nname = \"b\"\npath = \"src/other.rs\"\n",
            "src/main.rs",
        ),
        (
            "[[test]]\nname = \"b\"\npath = \"src/other.rs\"\n",
            "tests/a.rs",
        ),
        (
            "[[test]]\nname = \"a\"\npath = \"src/other.rs\"\n",
            "src/bin/a.rs",
        ),
    ] {
        let files = [(file, TEST), ("src/other.rs", "")];
        assert_eq!(with_entries(entries, &files), NONE, "{entries}");
    }
}

#[test]
fn a_target_is_known_however_its_path_is_written() {
    let off = "\ntest = false\n";
    for (path, file) in [
        ("./src/lib.rs", "src/lib.rs"),
        ("src/../src/./lib.rs", "src/lib.rs"),
    ] {
        let entries = format!("[lib]\npath = \"{path}\"{off}");
        let expected = [format!("test_ignored a {file}:2 new")];
        assert_eq!(with_entries(&entries, &[(file, TEST)]), expected, "{path}");
    }
    let entries = format!("[[test]]\nname = \"a\"\npath = \"./tests/a.rs\"{off}");
    assert_eq!(with_entries(&entries, &[("tests/a.rs", TEST)]).len(), 1);
}

#[test]
fn a_target_can_stand_outside_the_folder_of_its_package() {
    let manifest = |entries: &str| format!("{PACKAGE}{entries}");
    let named = manifest("[[test]]\nname = \"a\"\npath = \"../shared/a.rs\"\n");
    let files = |of_a, of_top| {
        [
            ("a/Cargo.toml", of_a),
            ("Cargo.toml", of_top),
            ("shared/a.rs", TEST),
        ]
    };
    let off = ["test_ignored a shared/a.rs:2 new"];
    assert_eq!(
        changed(&files(&named, PACKAGE), &files(PACKAGE, PACKAGE)),
        off
    );
    // One package that runs it is enough.
    let not_run = named.clone() + "test = false\n";
    let top = manifest("[[test]]\nname = \"a\"\npath = \"shared/a.rs\"\n");
    assert_eq!(changed(&files(&named, &top), &files(&not_run, &top)), NONE);
    let neither = files(&not_run, PACKAGE);
    assert_eq!(changed(&files(&named, PACKAGE), &neither), off);
}

#[test]
fn a_mod_means_the_file_that_the_compiler_takes() {
    let files = |manifest, root: (&'static str, &'static str), module, other| {
        [
            ("Cargo.toml", manifest),
            root,
            (module, TEST),
            (other, "// no test"),
        ]
    };
    let custom = "[package]\nname = \"x\"\n[lib]\npath = \"src/top.rs\"\n";
    for (manifest, root, module, other) in [
        (PACKAGE, "src/lib.rs", "src/a.rs", "src/lib/a.rs"),
        (
            PACKAGE,
            "tests/t/main.rs",
            "tests/t/a.rs",
            "tests/t/main/a.rs",
        ),
        (
            PACKAGE,
            "src/bin/t.rs",
            "src/bin/a/mod.rs",
            "src/bin/t/a.rs",
        ),
        (custom, "src/top.rs", "src/a.rs", "src/top/a.rs"),
    ] {
        let with = files(manifest, (root, "mod a;"), module, other);
        let without = files(manifest, (root, ""), module, other);
        let gone = [format!("test_ignored a {module}:2 new")];
        assert_eq!(changed(&with, &without), gone, "{root}");
    }
}

#[test]
fn a_path_can_be_written_as_any_string() {
    let files = |root| {
        [
            ("Cargo.toml", PACKAGE),
            ("src/lib.rs", root),
            ("src/other.rs", TEST),
        ]
    };
    let plain = files("#[path = \"other.rs\"] mod a;");
    for root in [
        "#[path = r\"other.rs\"] mod a;",
        "#[path = r#\"other.rs\"#] mod a;",
        "#[path = \"oth\\u{65}r.rs\"] mod a;",
        "#[cfg_attr(any(), path = \"x.rs\")] #[path = \"other.rs\"] mod a;",
        "include!(r\"other.rs\");",
    ] {
        assert_eq!(changed(&plain, &files(root)), NONE, "{root}");
    }
}
