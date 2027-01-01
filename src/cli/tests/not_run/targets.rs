//! Rust files that `cargo test` no longer builds.

use super::{NONE, changed, reasons};

pub(super) const TEST: &str = "#[test]\nfn a() {\n    assert_eq!(f(), 1);\n}\n";
pub(super) const PACKAGE: (&str, &str) = ("Cargo.toml", "[package]\nname = \"x\"\n");
const NO_MOD: &str = "no `mod` takes this file into a crate";

/// A package whose test stands in `file`, taken in by `root` or not.
fn package<'a>(root: (&'a str, &'a str), file: &'a str) -> [(&'a str, &'a str); 3] {
    [PACKAGE, root, (file, TEST)]
}

#[test]
fn a_file_that_no_mod_takes_in_any_more_does_not_run() {
    for (root, taken_in, file) in [
        ("tests/it/main.rs", "mod t;", "tests/it/t.rs"),
        ("tests/it/main.rs", "mod t;", "tests/it/t/mod.rs"),
        ("src/lib.rs", "#[cfg(test)] mod t;", "src/t.rs"),
        ("src/lib.rs", "mod m { mod t; }", "src/m/t.rs"),
        ("src/lib.rs", "some! { mod r#t; }", "src/t.rs"),
        (
            "src/lib.rs",
            "#[path = \"../x/other.rs\"] mod t;",
            "x/other.rs",
        ),
        (
            "src/lib.rs",
            "#[cfg_attr(unix, path = \"other.rs\")] mod t;",
            "src/other.rs",
        ),
        (
            "src/lib.rs",
            "#[path = \"./other.rs\"] mod t;",
            "src/other.rs",
        ),
        (
            "src/lib.rs",
            "mod m { include!(\"parts/t.rs\"); }",
            "src/parts/t.rs",
        ),
        ("src/bin/tool.rs", "mod t;", "src/bin/t/mod.rs"),
    ] {
        let (before, after) = (package((root, taken_in), file), package((root, ""), file));
        assert_eq!(
            changed(&before, &after),
            [format!("test_ignored a {file}:2 new")],
            "{taken_in}"
        );
        assert_eq!(reasons(&before, &after), [NO_MOD]);
        assert_eq!(changed(&after, &before), NONE);
    }
}

#[test]
fn cargo_finds_a_file_right_in_the_tests_folder_by_itself() {
    let files = |root| package(("tests/all.rs", root), "tests/t.rs");
    assert_eq!(changed(&files("mod t;"), &files("")), NONE);
}

#[test]
fn what_a_lost_file_takes_in_is_lost_with_it() {
    let files = |root| {
        [
            PACKAGE,
            ("src/lib.rs", root),
            ("src/m.rs", "mod t;"),
            ("src/m/t.rs", TEST),
            // The same name in the folder above is another file.
            ("src/t.rs", ""),
        ]
    };
    assert_eq!(
        changed(&files("mod m; mod t;"), &files("mod t;")),
        ["test_ignored a src/m/t.rs:2 new"]
    );
    // Two files that take each other in are not reached by that.
    let round = |root| {
        [
            PACKAGE,
            ("src/lib.rs", root),
            ("src/m.rs", "mod t;"),
            (
                "src/m/t.rs",
                "#[path = \"../m.rs\"] mod m;\n#[test]\nfn a() {}\n",
            ),
        ]
    };
    assert_eq!(
        changed(&round("mod m;"), &round("")),
        ["test_ignored a src/m/t.rs:3 new"]
    );
}

#[test]
fn a_test_that_moved_into_a_file_nobody_takes_in_does_not_run() {
    let before = [PACKAGE, ("src/lib.rs", TEST)];
    let after = [PACKAGE, ("src/lib.rs", ""), ("src/tests.rs", TEST)];
    assert_eq!(
        changed(&before, &after),
        ["test_ignored a src/tests.rs:2 new"]
    );
}

/// A macro may take the file in, which nobody can see. So a mark at the test still counts.
#[test]
fn a_mark_is_reported_even_where_the_file_seems_to_be_left_out() {
    let files = |test| {
        [
            PACKAGE,
            ("src/lib.rs", "all_modules!();"),
            ("src/t.rs", test),
        ]
    };
    let marked = format!("#[ignore]\n{TEST}");
    assert_eq!(
        changed(&files(TEST), &files(&marked)),
        ["test_ignored a src/t.rs:3 new"]
    );
    assert_eq!(changed(&files(&marked), &files(&marked)), NONE);
}

/// What happens when a file has grown too long.
#[test]
fn a_split_file_loses_only_what_no_mod_takes_in() {
    let test = |name: &str| format!("#[test]\nfn {name}() {{ assert!({name}()); }}\n");
    let (one, two) = (test("one"), test("two"));
    let long = format!("{one}{two}");
    let before = [PACKAGE, ("tests/all.rs", long.as_str())];
    let split = |root| {
        [
            PACKAGE,
            ("tests/all/main.rs", root),
            ("tests/all/one.rs", one.as_str()),
            ("tests/all/two.rs", two.as_str()),
        ]
    };
    assert_eq!(changed(&before, &split("mod one;\nmod two;\n")), NONE);
    assert_eq!(
        changed(&before, &split("mod one;\n")),
        ["test_ignored two tests/all/two.rs:2 new"]
    );
}

#[test]
fn a_cfg_at_the_mod_counts_for_its_file() {
    let files = |root| package(("src/lib.rs", root), "src/t.rs");
    let plain = files("mod t;");
    for (root, is_off) in [
        ("#[cfg(false)] mod t;", true),
        ("#[cfg(unix)] mod t;", true),
        ("#[cfg(unix)] mod m { #[path = \"../t.rs\"] mod t; }", true),
        ("#![cfg(unix)] mod t;", true),
        ("#[cfg(test)] mod t;", false),
        // One way in is enough.
        ("#[cfg(unix)] mod t; #[cfg(test)] mod t;", false),
        ("#[cfg(test)] mod t; #[cfg(unix)] mod t;", false),
    ] {
        let expected = is_off.then(|| "test_ignored a src/t.rs:2 new".to_owned());
        assert_eq!(
            changed(&plain, &files(root)),
            Vec::from_iter(expected),
            "{root}"
        );
    }
    assert_eq!(
        reasons(&plain, &files("#[cfg(unix)] mod t;")),
        ["a `cfg` in src/lib.rs covers its `mod`"]
    );
    assert_eq!(changed(&files("#[cfg(unix)] mod t;"), &files("")).len(), 1);
}

/// The file beside `mod.rs` is meant, and one below its name is another.
#[test]
fn a_mod_in_a_mod_rs_means_the_file_beside_it() {
    let files = |root| {
        [
            PACKAGE,
            ("src/lib.rs", "mod m;"),
            ("src/m/mod.rs", root),
            ("src/m/t.rs", ""),
            ("src/m/mod/t.rs", TEST),
        ]
    };
    let named = files("#[path = \"mod/t.rs\"] mod t;");
    assert_eq!(
        changed(&named, &files("mod t;")),
        ["test_ignored a src/m/mod/t.rs:2 new"]
    );
}

#[test]
fn a_path_that_always_counts_leaves_the_usual_file_out() {
    const ONE_PLATFORM: &str = "a `cfg` in src/lib.rs covers its `mod`";
    for (attributes, why) in [
        ("#[path = \"o.rs\"]", Some(NO_MOD)),
        (
            "#[path = \"o.rs\"] #[cfg_attr(unix, path = \"p.rs\")]",
            Some(NO_MOD),
        ),
        ("#[cfg_attr(test, path = \"o.rs\")]", Some(NO_MOD)),
        ("#[cfg_attr(unix, path = \"p.rs\")]", Some(ONE_PLATFORM)),
        ("#[cfg_attr(false, path = \"p.rs\")]", None),
    ] {
        let root = format!("{attributes} mod t;");
        let before = package(("src/lib.rs", "mod t;"), "src/t.rs");
        let after = package(("src/lib.rs", &root), "src/t.rs");
        assert_eq!(
            reasons(&before, &after),
            Vec::from_iter(why),
            "{attributes}"
        );
    }
}

#[test]
fn only_a_real_mod_takes_a_file_in() {
    let files = |root, file| package(("src/lib.rs", root), file);
    for (taken_in, other, file) in [
        ("some! { mod t; }", "some! { mod t, }", "src/t.rs"),
        (
            "#[path = \"o.rs\"] mod t;",
            "#[doc = \"o.rs\"] mod t;",
            "src/o.rs",
        ),
    ] {
        assert_eq!(
            changed(&files(taken_in, file), &files(other, file)),
            [format!("test_ignored a {file}:2 new")],
            "{other}"
        );
    }
}

/// At an inline module it names the folder.
#[test]
fn a_path_at_an_inline_module_is_its_folder() {
    let files = |root, file| package(("src/lib.rs", root), file);
    let old = files("mod t;", "src/t.rs");
    for (root, file) in [
        ("#[path = \"sub\"] mod m { mod t; }", "src/sub/t.rs"),
        ("#[path = \"sub\"] mod m { } mod t;", "src/t.rs"),
        ("#[path = \"sub\"] mod m { } mod n { mod t; }", "src/n/t.rs"),
        (
            "#[path = \"sub\"] mod m { mod n { mod t; } }",
            "src/sub/n/t.rs",
        ),
    ] {
        assert_eq!(changed(&old, &files(root, file)), NONE, "{root}");
    }
    assert_eq!(
        changed(
            &old,
            &files("#[path = \"sub\"] mod m { mod t; }", "src/m/t.rs")
        )
        .len(),
        1
    );
}
