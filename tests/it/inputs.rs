//! What is read, and what is said when it cannot be (INV-8, INV-9).

use std::fs;
use std::os::unix::fs::symlink;

use crate::support::{Repo, Run};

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
