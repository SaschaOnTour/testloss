//! Whatever keeps the comparison from being complete is an error (INV-6, INV-8).

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;

use crate::support::{Repo, Run};

const TEST: &str = "#[test]\nfn a() {\n    assert!(x);\n}\n";

fn fails(repo: &Repo, args: &[&str]) -> String {
    let Run {
        code,
        stdout,
        stderr,
    } = repo.run(args);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    stderr
}

#[test]
fn an_unknown_revision_is_named() {
    let repo = Repo::new(&[("src/lib.rs", TEST)]);
    assert!(fails(&repo, &["--base", "nowhere"]).contains("nowhere"));
    assert!(fails(&repo, &["--base=--all"]).contains("--all"));
    assert!(fails(&repo, &["--base=--since=1"]).contains("--since=1"));
    assert!(fails(&repo, &["--base", "HEAD:src/lib.rs"]).contains("HEAD:src/lib.rs"));
}

#[test]
fn every_unreadable_file_is_named_with_its_place_and_revision() {
    let repo = Repo::changed(
        &[("a.rs", "fn a() { \"\n"), ("b.rs", "\n\nlet x;\n")],
        &[("a.rs", TEST)],
    );
    let said = fails(&repo, &["--base", "HEAD"]);
    assert!(said.contains("in HEAD"), "{said}");
    assert!(
        said.contains("a.rs:1:10") && said.contains("b.rs:3:1"),
        "{said}"
    );
}

#[test]
fn a_rust_file_that_is_no_text_is_named() {
    let repo = Repo::new(&[]);
    repo.write("a.rs", b"// ok\n// \xc3\xa4\xff\n");
    assert!(fails(&repo, &["--base", "HEAD"]).contains("a.rs:2:5: "));
}

#[test]
fn a_folder_outside_a_repository_is_an_error() {
    let repo = Repo::new(&[]);
    let outside = tempfile::tempdir().unwrap();
    let outside = outside.path().to_str().unwrap();
    let said = fails(&repo, &["--base", "HEAD", "--repo", outside]);
    assert!(said.contains("not a git repository"), "{said}");
}

#[test]
fn a_missing_git_is_an_error() {
    let repo = Repo::new(&[]);
    let output = repo
        .command()
        .args(["--base", "HEAD"])
        .env("PATH", "")
        .output();
    let run = Run::from(output.unwrap());
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("cannot run git"), "{}", run.stderr);
}

#[test]
fn a_file_left_out_by_a_sparse_checkout_is_an_error() {
    let repo = Repo::new(&[("a/a.rs", TEST), ("b/b.rs", TEST)]);
    repo.git(&["sparse-checkout", "set", "a"]);
    assert!(fails(&repo, &["--base", "HEAD"]).contains("b/b.rs"));
    let repo = Repo::new(&[("a.rs", TEST), ("testloss.toml", "")]);
    repo.git(&["sparse-checkout", "set", "--no-cone", "a.rs"]);
    assert!(fails(&repo, &["--base", "HEAD"]).contains("testloss.toml"));
}

/// What is said when git has lost the content of this file, the only one there is.
fn lost_by_git(path: &str, content: &str) -> String {
    let repo = Repo::new(&[(path, content)]);
    let id = repo.git(&["rev-parse", &format!("HEAD:{path}")]);
    let (folder, file) = id.trim().split_at(2);
    repo.remove(&format!(".git/objects/{folder}/{file}"));
    fails(&repo, &["--base", "HEAD"])
}

#[test]
fn a_damaged_repository_is_an_error() {
    let said = lost_by_git("a.rs", TEST);
    assert!(said.contains("a.rs"), "{said}");
    let said = lost_by_git("testloss.toml", "exclude = []\n");
    assert!(said.contains("testloss.toml: missing"), "{said}");
}

#[test]
fn wrong_arguments_are_an_error() {
    let repo = Repo::new(&[]);
    fails(&repo, &[]);
    fails(&repo, &["--base", "HEAD", "--format", "xml"]);
}

/// What is said when nobody may look at `path`.
fn closed(repo: &Repo, path: &str) -> String {
    let path = repo.path().join(path);
    let mode = fs::metadata(&path).unwrap().permissions();
    fs::set_permissions(&path, Permissions::from_mode(0o000)).unwrap();
    let run = repo.run(&["--base", "HEAD"]);
    fs::set_permissions(&path, mode).unwrap();
    assert_eq!((run.code, run.stdout.as_str()), (2, ""));
    run.stderr
}

#[test]
fn a_file_that_may_not_be_read_is_an_error() {
    let repo = Repo::new(&[("deep/a.rs", TEST)]);
    let said = closed(&repo, "deep/a.rs");
    assert!(said.contains("cannot read deep/a.rs"), "{said}");
}

/// Nobody asks for it, as the change that brings it excludes it.
#[test]
fn a_new_file_that_is_excluded_is_not_even_read() {
    let repo = Repo::new(&[("testloss.toml", "")]);
    repo.write("testloss.toml", "exclude = [\"vendor/**\"]\n");
    repo.write("vendor/a.rs", TEST);
    let file = repo.path().join("vendor/a.rs");
    fs::set_permissions(file, Permissions::from_mode(0o000)).unwrap();
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
}

#[test]
fn a_file_in_a_folder_that_may_not_be_entered_is_an_error() {
    let repo = Repo::new(&[("deep/a.rs", TEST)]);
    let said = closed(&repo, "deep");
    assert!(said.contains("deep"), "{said}");
}

#[test]
fn a_new_folder_that_git_cannot_look_into_is_an_error() {
    let repo = Repo::new(&[("a.rs", TEST)]);
    repo.write("closed/test_x.py", "def broken(\n");
    let said = closed(&repo, "closed");
    assert!(said.contains("closed/"), "{said}");
}

#[test]
fn a_report_that_cannot_be_printed_is_an_error() {
    let repo = Repo::new(&[]);
    let (reader, nobody_reads) = std::io::pipe().unwrap();
    drop(reader);
    let output = repo
        .command()
        .args(["--base", "HEAD"])
        .stdout(nobody_reads)
        .output();
    let run = Run::from(output.unwrap());
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("cannot print the report"),
        "{}",
        run.stderr
    );
}
