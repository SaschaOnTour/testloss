//! Answers in a form git has never given so far.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::command::Git;
use super::{blobs, listing, working_tree};

const ALL: fn(&str) -> bool = |_| true;

#[test]
fn a_list_in_an_unknown_form_is_an_error() {
    for list in [
        &b"100644 blob abc a.rs\0"[..],
        b"100644 blob\ta.rs\0",
        b"\ta.rs\0",
    ] {
        let error = listing::blobs(list, &ALL).unwrap_err().to_string();
        assert!(error.contains("a.rs"), "{error}");
    }
    let error = listing::working_paths(b"H\0", &ALL).unwrap_err();
    assert!(error.to_string().contains("unknown form"), "{error}");
}

#[test]
fn a_blob_that_is_not_answered_for_is_an_error_that_names_it() {
    let asked = |answer: &[u8]| {
        let blobs = listing::blobs(b"100644 blob abc\ta.rs\0", &ALL).unwrap();
        blobs::contents(blobs, answer).map(|files| files.len())
    };
    assert_eq!(asked(b"abc blob 2\nhi\n"), Ok(1));
    for answer in [
        &b""[..],
        b"abc missing\n",
        b"abc tree 2\nhi\n",
        b"other blob 2\nhi\n",
        b"abc blob 9\nhi\n",
        b"abc blob 2\nhi",
        b"abc blob 1\nhi\n",
    ] {
        let error = asked(answer).unwrap_err().to_string();
        assert!(error.contains("a.rs") && error.contains("abc"), "{error}");
        assert!(
            !answer.starts_with(b"abc missing") || error.ends_with("abc missing"),
            "{error}"
        );
    }
}

#[test]
fn a_path_nobody_asked_for_may_be_anything() {
    let none = |_: &str| false;
    assert_eq!(
        listing::blobs(b"100644 blob abc\t\xff\0", &none),
        Ok(vec![])
    );
    let error = listing::blobs(b"100644 blob abc\t\xff\0", &ALL).unwrap_err();
    assert!(error.to_string().contains("no UTF-8"), "{error}");
}

#[test]
fn a_git_that_does_not_read_its_input_is_an_error() {
    let git = Git::in_directory(Path::new("."));
    let long = "a\n".repeat(200_000);
    let error = git.answer(&["--version"], &long).unwrap_err().to_string();
    assert!(error.contains("cannot run git"), "{error}");
    // Its own words say more than that the pipe broke.
    let error = git
        .answer(&["cat-file", "--nonsense"], &long)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("nonsense") && !error.contains("cannot run git"),
        "{error}"
    );
}

#[test]
fn a_file_that_cannot_be_looked_up_is_an_error_and_a_missing_one_is_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let read = |path: &str| {
        let paths = BTreeSet::from([path.to_owned()]);
        working_tree::read(folder.path(), &paths).map(|files| files.len())
    };
    fs::write(folder.path().join("a"), "").unwrap();
    assert_eq!(read("a"), Ok(1));
    assert_eq!(read("b"), Ok(0));
    assert_eq!(read("a/b"), Ok(0));
    // No file can have such a name.
    let error = read(&"a".repeat(1_000)).unwrap_err().to_string();
    assert!(error.contains("cannot read aaa"), "{error}");
}
