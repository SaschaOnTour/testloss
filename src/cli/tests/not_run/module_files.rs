//! Which file a `mod name;` means, by the way in which its own file was taken in (INV-13).

use super::{NONE, changed};

const TEST: &str = "#[test]\nfn a() {\n    assert!(x);\n}\n";

/// The findings if `other.rs`, which the crate takes in by this line, takes in no file any more.
fn without_the_inner_mod(line: &str, files: &[(&str, &str)]) -> Vec<String> {
    let tree = |other| {
        let own = [
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/lib.rs", line),
        ];
        [&own, files, &[("src/other.rs", other)]].concat()
    };
    changed(&tree("mod inner;\n"), &tree(""))
}

/// The one beside it if the line names the file, and else the one in the folder of its name.
#[test]
fn a_mod_means_the_file_that_the_compiler_takes() {
    let (beside, below) = ("src/inner.rs", "src/other/inner.rs");
    for (line, meant, other) in [
        ("#[path = \"other.rs\"] mod thing;", beside, below),
        ("include!(\"other.rs\");", beside, below),
        ("mod other;", below, beside),
    ] {
        let lost = [format!("test_ignored a {meant}:2 new")];
        let found = without_the_inner_mod(line, &[(meant, TEST), (other, "")]);
        assert_eq!(found, lost, "{line}");
        let found = without_the_inner_mod(line, &[(meant, ""), (other, TEST)]);
        assert_eq!(found, NONE, "{line}");
    }
}

/// The compiler refuses a crate with both files. Here it only has to be the same one each time.
#[test]
fn of_two_files_for_one_mod_one_is_meant() {
    let files = [
        ("src/other/inner.rs", TEST),
        ("src/other/inner/mod.rs", TEST),
    ];
    let lost = ["test_ignored a src/other/inner.rs:2 new"];
    assert_eq!(without_the_inner_mod("mod other;", &files), lost);
}

/// Outside any inline module a path is seen from the file, wherever the modules in it stand.
#[test]
fn a_path_is_seen_from_the_file_it_stands_in() {
    let tree = |other| {
        [
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/lib.rs", "mod other;"),
            ("src/other.rs", other),
            ("src/x.rs", TEST),
        ]
    };
    let lost = ["test_ignored a src/x.rs:2 new"];
    assert_eq!(changed(&tree("#[path = \"x.rs\"] mod y;"), &tree("")), lost);
}

#[test]
fn a_file_that_is_named_in_every_build_runs_in_every_build() {
    let after = |lines: &str| {
        let tree = |lib| changed_from("mod other;", lib);
        tree(lines)
    };
    let ignored = ["test_ignored a src/other.rs:2 new"];
    assert_eq!(
        after("#[cfg_attr(unix, path = \"other.rs\")] mod other;"),
        NONE
    );
    assert_eq!(
        after("#[cfg(unix)] mod other;\n#[cfg(not(unix))] mod other;"),
        NONE
    );
    assert_eq!(
        after("#[cfg_attr(unix, path = \"none.rs\")] mod other;"),
        ignored
    );
}

/// The findings if the crate begins with these lines.
fn changed_from(before: &str, after: &str) -> Vec<String> {
    let tree = |lib| {
        [
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/lib.rs", lib),
            ("src/other.rs", TEST),
        ]
    };
    changed(&tree(before), &tree(after))
}
