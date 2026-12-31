//! What the program prints (INV-9).

use crate::support::Repo;

/// One of everything a report can say.
fn repository() -> Repo {
    let settings = "test_data = [\"data/**\"]\n";
    Repo::changed(
        &[
            ("testloss.toml", settings),
            ("src/lib.rs", include_str!("one_of_everything/old.txt")),
            ("a.snap", "a"),
            ("b.snap", "b"),
            ("data/a.txt", "1\n2\n3\n"),
            ("data/b.txt", "b"),
        ],
        &[
            ("testloss.toml", &format!("{settings}exclude = []\n")),
            ("src/lib.rs", include_str!("one_of_everything/new.txt")),
            ("a.snap", "A"),
            ("data/a.txt", "1\n3\n"),
        ],
    )
}

fn printed(repo: &Repo, args: &[&str]) -> String {
    let commit = repo.git(&["rev-parse", "HEAD"]);
    repo.run(args).stdout.replace(commit.trim(), "[commit]")
}

#[test]
fn a_report_as_text() {
    insta::assert_snapshot!(printed(&repository(), &["--base", "HEAD"]));
}

#[test]
fn a_report_as_json() {
    insta::assert_snapshot!(printed(
        &repository(),
        &["--base", "HEAD", "--format", "json"]
    ));
}

#[test]
fn an_empty_report_says_what_was_compared() {
    let repo = Repo::new(&[("src/lib.rs", "#[test]\nfn a() {}\n")]);
    let run = repo.run(&["--base", "HEAD"]);
    assert_eq!(run.code, 0);
    insta::assert_snapshot!(printed(&repo, &["--base", "HEAD"]));
}

#[test]
fn the_help_names_the_exit_codes() {
    let run = Repo::new(&[]).run(&["--help"]);
    assert_eq!(run.code, 0);
    insta::assert_snapshot!(run.stdout);
}
