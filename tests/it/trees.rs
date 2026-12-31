//! Which files belong to the two trees (INV-10).

use std::os::unix::fs::symlink;

use crate::support::Repo;

const NONE: [&str; 0] = [];
const TEST: &str = "#[test]\nfn a() {\n    assert!(x);\n}\n";
const VANISHED: [&str; 1] = ["test_vanished a a.rs:2 old 1->0 tests"];

#[test]
fn untracked_files_count_and_ignored_ones_do_not() {
    let repo = Repo::new(&[("a.rs", TEST), (".gitignore", "ignored.rs\n")]);
    repo.remove("a.rs");
    repo.write("ignored.rs", TEST);
    assert_eq!(repo.findings(), VANISHED);
    repo.write("b.rs", TEST);
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn what_is_staged_does_not_matter_only_what_is_on_disk() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    repo.write("a.rs", "");
    repo.git(&["add", "a.rs"]);
    repo.write("a.rs", TEST);
    assert_eq!(repo.findings(), NONE);
    repo.git(&["add", "a.rs"]);
    repo.write("a.rs", "");
    assert_eq!(repo.findings(), VANISHED);
}

#[test]
fn an_older_revision_is_compared_with_the_working_tree() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    repo.write("a.rs", "");
    repo.commit();
    assert_eq!(repo.findings(), NONE);
    assert_eq!(repo.run(&["--base", "HEAD~1"]).code, 1);
}

#[test]
fn a_folder_of_the_repository_stands_for_the_whole() {
    let repo = Repo::new(&[("a.rs", TEST), ("deep/b.rs", "")]);
    repo.remove("a.rs");
    let folder = repo.path().join("deep");
    let output = repo
        .command()
        .args(["--base", "HEAD"])
        .current_dir(&folder)
        .output();
    assert_eq!(output.unwrap().status.code(), Some(1));
    assert_eq!(repo.run(&["--base", "HEAD", "--repo", "deep"]).code, 1);
}

#[test]
fn links_are_not_followed() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    symlink("a.rs", repo.path().join("link.rs")).unwrap();
    symlink("missing", repo.path().join("broken.rs")).unwrap();
    repo.commit();
    assert_eq!(repo.findings(), NONE);
    repo.remove("link.rs");
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn a_file_that_became_a_folder_is_gone() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    repo.remove("a.rs");
    repo.write("a.rs/readme", "");
    assert_eq!(repo.findings(), VANISHED);
}

#[test]
fn odd_names_and_attributes_of_git_change_nothing() {
    let repo = Repo::new(&[
        ("with space \"ä\n.rs", TEST),
        (".gitattributes", "*.rs export-ignore eol=crlf\n"),
    ]);
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn many_large_files_are_read_whole() {
    let repo = Repo::new(&[]);
    for index in 0..40 {
        let filler = "// filler\n".repeat(20_000);
        let test = TEST.replace("fn a", &format!("fn a{index}"));
        repo.write(&format!("f{index}.rs"), filler + &test);
    }
    repo.commit();
    assert_eq!(repo.findings(), NONE);
}

#[test]
fn a_run_leaves_the_repository_as_it_was() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    // Same content with another time: git would like to note that in its index.
    repo.write("a.rs", TEST);
    let index = || std::fs::read(repo.path().join(".git/index")).unwrap();
    let before = index();
    assert_eq!(repo.findings(), NONE);
    assert_eq!(index(), before);
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}
