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
        ("src//lib.rs", "src/lib.rs"),
        (".//src///lib.rs", "src/lib.rs"),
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

/// Without a package above it, too.
#[test]
fn a_target_above_its_package_can_be_switched_off() {
    let named = format!("{PACKAGE}[[test]]\nname = \"a\"\npath = \"../checks.rs\"\n");
    let not_run = format!("{named}test = false\n");
    let files = |manifest| [("p/Cargo.toml", manifest), ("checks.rs", TEST)];
    assert_eq!(
        changed(&files(&named), &files(&not_run)),
        ["test_ignored a checks.rs:2 new"]
    );
    assert_eq!(changed(&files(&not_run), &files(&named)), NONE);
}

/// A program of the name of its package can stand in `src/bin` like any other.
#[test]
fn a_program_named_like_its_package_can_stand_in_each_usual_place() {
    let off = "[[bin]]\nname = \"x\"\ntest = false\n";
    for file in ["src/main.rs", "src/bin/x.rs", "src/bin/x/main.rs"] {
        assert_eq!(
            with_entries(off, &[(file, TEST)]),
            [format!("test_ignored a {file}:2 new")]
        );
    }
    assert_eq!(with_entries(off, &[("src/bin/y.rs", TEST)]), NONE);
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

/// Within an inline module a path is seen from the folder of that module.
#[test]
fn a_path_in_an_inline_module_is_seen_from_its_folder() {
    let with = |path: &str| {
        let lib = format!("mod m {{ #[path = \"{path}\"] mod b; }}\n");
        let before = [
            ("Cargo.toml", PACKAGE),
            ("src/lib.rs", "mod m { mod b; }\n"),
            ("src/m/b.rs", TEST),
        ];
        let after = [before[0], ("src/lib.rs", lib.as_str()), before[2]];
        changed(&before, &after)
    };
    assert_eq!(with("b.rs"), NONE);
    assert_eq!(with("../m/b.rs"), NONE);
    assert_eq!(with("m/b.rs"), ["test_ignored a src/m/b.rs:2 new"]);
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

#[test]
fn a_path_that_leads_out_of_the_repository_takes_nothing_in() {
    let with = |path: &str| {
        let lib = format!("#[path = \"{path}\"]\nmod b;\n");
        let files = |lib: &str| {
            let files = [
                ("Cargo.toml", PACKAGE),
                ("src/lib.rs", lib),
                ("src/x/b.rs", TEST),
                ("x/b.rs", TEST),
            ];
            files.map(|(path, text)| (path.to_owned(), text.to_owned()))
        };
        let (old, new) = (files("#[path = \"x/b.rs\"]\nmod b;\n"), files(&lib));
        let [old, new] =
            [&old, &new].map(|files| files.each_ref().map(|(path, text)| (&**path, &**text)));
        changed(&old, &new)
    };
    assert_eq!(with("./x/../x/b.rs"), NONE);
    assert_eq!(with("../src/x/b.rs"), NONE);
    for path in ["/x/b.rs", "../../x/b.rs", "../../src/x/b.rs"] {
        assert_eq!(with(path), ["test_ignored a src/x/b.rs:2 new"], "{path}");
    }
}
