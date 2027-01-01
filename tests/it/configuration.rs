//! `testloss.toml` and `--config`.

use crate::support::{Repo, Run};

const NONE: [&str; 0] = [];

fn with_settings(settings: &str, before: &str) -> Repo {
    Repo::changed(
        &[("testloss.toml", settings), ("src/lib.rs", before)],
        &[("testloss.toml", settings)],
    )
}

fn fails(settings: &str) -> String {
    let Run {
        code,
        stdout,
        stderr,
    } = with_settings(settings, "").run(&["--base", "HEAD"]);
    assert_eq!((code, stdout.as_str()), (2, ""));
    stderr
}

#[test]
fn a_project_can_name_its_own_test_attributes_and_assertions() {
    let settings = "test_attributes = [\"scenario\"]\nassertions = [\"ensure\", \"verify\"]\n";
    let source =
        "#[my::scenario]\nfn a() {}\nfn b() {\n    ensure!(x);\n    verify(x);\n    other(x);\n}\n";
    assert_eq!(
        with_settings(settings, source).findings(),
        [
            "test_vanished a src/lib.rs:2 old 1->0 tests",
            "helper_vanished b src/lib.rs:3 old 2->0 assertions"
        ]
    );
    assert_eq!(with_settings("", source).findings(), NONE);
}

#[test]
fn excluded_files_are_not_compared_and_need_not_be_rust() {
    let settings = "exclude = [\"src/*.rs\"]\n";
    assert_eq!(with_settings(settings, "fn broken(").findings(), NONE);
}

#[test]
fn a_star_stays_within_its_folder() {
    let settings = ("testloss.toml", "exclude = [\"src/*.rs\"]\n");
    let deep = ("src/deep/a.rs", "#[test]\nfn a() {}\n");
    assert_eq!(
        Repo::changed(&[settings, deep], &[settings]).findings(),
        ["test_vanished a src/deep/a.rs:2 old 1->0 tests"]
    );
}

#[test]
fn a_pattern_without_a_slash_fits_in_every_folder() {
    let deep = ("src/deep/a.rs", "#[test]\nfn a() {}\n");
    let excluded = |pattern: &str| {
        let settings = format!("exclude = [\"{pattern}\"]\n");
        let settings = ("testloss.toml", settings.as_str());
        Repo::changed(&[settings, deep], &[settings])
            .findings()
            .is_empty()
    };
    assert!(excluded("a.rs") && excluded("src/**") && excluded("src/deep/*"));
    assert!(!excluded("deep/*") && !excluded("b.rs"));
}

#[test]
fn every_pattern_and_helper_that_is_named_in_vain_is_pointed_out_in_order() {
    let settings = "exclude = [\"a\"]\ntest_data = [\"b\", \"testloss.toml\"]\n\
        python.files = [\"c\"]\nshell.files = [\"d\"]\nshell.helpers.e = [\"f\"]\n";
    let run = Repo::new(&[("testloss.toml", settings)]).run(&["--base", "HEAD"]);
    let notes = run.stdout.lines().filter(|line| line.starts_with("note"));
    let patterns: Vec<_> = notes.filter_map(|note| note.split(' ').nth(4)).collect();
    assert_eq!(patterns, ["a", "b", "c", "d", "e", "f"]);
}

#[test]
fn an_unknown_key_is_an_error_that_names_it() {
    let said = fails("excludes = []\n");
    assert!(
        said.contains("testloss.toml") && said.contains("excludes"),
        "{said}"
    );
}

#[test]
fn a_broken_file_or_pattern_is_an_error() {
    assert!(fails("exclude = [").contains("testloss.toml"));
    assert!(fails("exclude = [\"a[\"]\n").contains("a["));
    let folder = Repo::new(&[("testloss.toml/a", "")]).run(&["--base", "HEAD"]);
    assert_eq!(folder.code, 2);
    assert!(folder.stderr.contains("testloss.toml"), "{}", folder.stderr);
}

#[test]
fn a_configuration_can_be_named() {
    let source = "#[test]\nfn a() {}\n";
    let repo = with_settings("", source);
    let other = tempfile::tempdir().unwrap();
    let file = other.path().join("other.toml");
    std::fs::write(&file, "exclude = [\"**/*.rs\"]\n").unwrap();
    let run = repo.run(&["--base", "HEAD", "--config", file.to_str().unwrap()]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let run = repo.run(&["--base", "HEAD", "--config", "missing.toml"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("missing.toml"), "{}", run.stderr);
}

#[test]
fn a_configuration_is_read_from_the_older_revision_too() {
    for file in ["testloss.toml", "ci/extra.toml"] {
        let names = (file, "[shell.helpers]\n\"a.sh\" = [\"expect\"]\n");
        let repo = Repo::changed(
            &[names, ("a.sh", "expect b\n")],
            &[(file, ""), ("a.sh", "")],
        );
        let run = repo.run(&["--base", "HEAD", "--config", file]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        let hint = "note: only the older configuration names the helper expect";
        assert!(run.stdout.contains(hint), "{}", run.stdout);
        assert!(
            run.stdout.contains("expect b: test vanished"),
            "{}",
            run.stdout
        );
    }
}

#[test]
fn a_change_of_the_configuration_itself_is_pointed_out() {
    let repo = Repo::changed(&[], &[("testloss.toml", "exclude = [\"src/**\"]\n")]);
    let notice = "note: testloss.toml is not the one of the older revision";
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 0);
    assert!(run.stdout.contains(notice), "{}", run.stdout);
    repo.commit();
    assert!(!repo.run(&["--base", "HEAD"]).stdout.contains(notice));
}
