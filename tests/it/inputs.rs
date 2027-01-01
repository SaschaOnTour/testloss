//! What is read, and what is said when it cannot be (INV-8, INV-9).

use std::fs;
use std::os::unix::fs::symlink;

use crate::support::{Repo, Run};

const NONE: [&str; 0] = [];
const TEST: &str = "#[test]\nfn a() {\n    assert!(x);\n}\n";

fn run(repo: &Repo, args: &[&str]) -> Run {
    repo.run(&[&["--base", "HEAD"], args].concat())
}

#[test]
fn a_file_behind_a_linked_folder_does_not_stand_in_for_the_old_one() {
    let settings = ("testloss.toml", "exclude = [\"outside/**\"]\n");
    let repo = Repo::changed(
        &[settings, ("src/deep/a.rs", TEST)],
        &[settings, ("outside/deep/a.rs", TEST)],
    );
    fs::remove_dir_all(repo.path().join("src")).unwrap();
    symlink("outside", repo.path().join("src")).unwrap();
    let gone = ["test_vanished a src/deep/a.rs:2 old 1->0 tests"];
    assert_eq!(repo.findings(), gone);
}

#[test]
fn a_configuration_that_is_a_dangling_link_is_an_error() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    symlink("nowhere", repo.path().join("testloss.toml")).unwrap();
    let run = run(&repo, &[]);
    assert_eq!((run.code, run.stdout.as_str()), (2, ""));
    assert!(run.stderr.contains("testloss.toml"), "{}", run.stderr);
}

#[test]
fn a_named_configuration_that_changed_is_pointed_out() {
    let hides = "exclude = [\"*.rs\"]\n";
    for file in ["ci/extra.toml", "extra.toml"] {
        let repo = Repo::changed(&[("a.rs", TEST), (file, "")], &[(file, hides)]);
        let notice = format!("note: {file} is not the one of the older revision");
        let said = run(&repo, &["--config", file]).stdout;
        assert!(said.contains(&notice), "{said}");
        repo.commit();
        let said = run(&repo, &["--config", file]).stdout;
        assert!(!said.contains("older revision"), "{said}");
    }
}

#[test]
fn a_configuration_that_git_ignores_is_pointed_out() {
    let ignored = (".gitignore", "testloss.toml\n");
    let repo = Repo::changed(
        &[("a.rs", TEST), ignored],
        &[ignored, ("testloss.toml", "exclude = [\"*.rs\"]\n")],
    );
    let said = run(&repo, &[]).stdout;
    let notice = "note: testloss.toml is not the one of the older revision";
    assert!(said.contains(notice), "{said}");
}

#[test]
fn a_configuration_that_was_deleted_is_pointed_out() {
    let repo = Repo::changed(&[("testloss.toml", "assertions = [\"ensure\"]\n")], &[]);
    let said = run(&repo, &[]).stdout;
    assert!(said.contains("note: testloss.toml is not"), "{said}");
}

#[test]
fn a_configuration_outside_the_repository_is_pointed_out() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("other.toml");
    fs::write(&file, "").unwrap();
    let file = file.to_str().unwrap();
    let said = run(&repo, &["--config", file]).stdout;
    let notice = format!("note: {file} stands outside the repository");
    assert!(said.contains(&notice), "{said}");
}

#[test]
fn an_excluded_snapshot_or_data_file_is_not_compared() {
    let settings = "exclude = [\"vendor/**\"]\ntest_data = [\"*.txt\"]\n";
    let settings = ("testloss.toml", settings);
    let excluded = [settings, ("vendor/a.snap", "a"), ("vendor/b.txt", "b")];
    assert_eq!(Repo::changed(&excluded, &[settings]).findings(), NONE);
}

#[test]
fn a_rule_at_the_top_of_a_snapshot_is_a_header_only_where_insta_wrote_it() {
    let changed = |old: &str, new: &str| {
        let repo = Repo::changed(&[("a.snap", old)], &[("a.snap", new)]);
        repo.findings()
    };
    let snapshot_changed = ["snapshot_changed a.snap new"];
    assert_eq!(
        changed("---\nold\n---\nx\n", "---\nnew\n---\nx\n"),
        snapshot_changed
    );
    assert_eq!(
        changed("---\nkey: 1\n---\nx\n", "---\nkey: 2\n---\nx\n"),
        snapshot_changed
    );
    for key in [
        "source",
        "assertion_line",
        "description",
        "expression",
        "info",
        "input_file",
        "snapshot_kind",
        "extension",
        "created",
        "creator",
    ] {
        let [old, new] = ["1", "2"].map(|value| format!("---\n{key}: {value}\n---\nx\n"));
        assert_eq!(changed(&old, &new), NONE, "{key}");
    }
}

#[test]
fn how_lines_end_is_no_part_of_a_snapshot() {
    let changed = |old: &str, new: &str| {
        let repo = Repo::changed(&[("a.snap", old)], &[("a.snap", new)]);
        repo.findings()
    };
    let snapshot = |line: usize| format!("---\nassertion_line: {line}\n---\nx\ny\n");
    let windows = |line| snapshot(line).replace('\n', "\r\n");
    assert_eq!(changed(&windows(1), &windows(2)), NONE);
    assert_eq!(changed(&snapshot(1), &windows(1)), NONE);
    assert_eq!(changed("x\ry", "xy").len(), 1);
    assert_eq!(changed("\0\r\n", "\0\n").len(), 1);
}
