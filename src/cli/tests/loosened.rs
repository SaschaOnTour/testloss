//! A change of the configuration does not hide what it lost (INV-9).

use super::support::{Files, Repo};

const SETTINGS: &str = "testloss.toml";
const CHANGED: &str = "note: testloss.toml is not the one of the older revision";
const NONE: [&str; 0] = [];

/// What is found when one file loses its content together with a change of the configuration.
fn lost(settings: [&str; 2], path: &str, content: [&str; 2]) -> Vec<String> {
    repo(settings, path, content).findings_without_lines()
}

fn repo(settings: [&str; 2], path: &str, content: [&str; 2]) -> Repo {
    let tree = |which: usize| [(SETTINGS, settings[which]), (path, content[which])];
    Repo::changed(&tree(0), &tree(1))
}

/// The notes of a run.
fn notes(repo: &Repo) -> Vec<String> {
    let run = repo.run();
    assert_ne!(run.code, 2, "{}", run.stderr);
    let notes = run.stdout.lines().filter(|line| line.starts_with("note: "));
    notes.map(str::to_owned).collect()
}

#[test]
fn a_helper_that_is_named_no_more_still_says_what_its_cases_were() {
    let settings = [
        "shell.helpers.\"a.sh\" = [\"run\", \"expect\"]\n",
        "shell.helpers.\"a.sh\" = [\"run\"]\n",
    ];
    let script = ["run a\nexpect b\n", "run a\n"];
    assert_eq!(
        lost(settings, "a.sh", script),
        ["test_vanished expect b a.sh old 1->0 tests"]
    );
}

#[test]
fn a_name_that_asserts_or_makes_a_test_is_looked_for_if_either_configuration_has_it() {
    let names = "test_attributes = [\"scenario\"]\nassertions = [\"ensure\"]\n";
    let source = "#[scenario]\nfn a() {}\nfn b() {\n    ensure!(x);\n}\n";
    for settings in [[names, ""], ["", names], [names, names]] {
        assert_eq!(
            lost(settings, "src/lib.rs", [source, "fn b() {}\n"]),
            [
                "fewer_assertions b src/lib.rs new 1->0 assertions",
                "test_vanished a src/lib.rs old 1->0 tests"
            ]
        );
    }
}

#[test]
fn a_file_that_the_older_configuration_names_is_compared() {
    let of_python = ["python.files = [\"checks/*.py\"]\n", ""];
    let python = ["def test_a():\n    assert x\n", ""];
    assert_eq!(
        lost(of_python, "checks/a.py", python),
        ["test_vanished test_a checks/a.py old 1->0 tests"]
    );
    let of_shell = ["shell.files = [\"checks/*\"]\n", ""];
    assert_eq!(
        lost(of_shell, "checks/a", ["test_a() { :; }\ntest_a\n", ""]),
        ["test_vanished test_a checks/a old 1->0 tests"]
    );
    let of_data = ["test_data = [\"cases/*.txt\"]\n", ""];
    assert_eq!(
        lost(of_data, "cases/a.txt", ["a\nb\n", "a\n"]),
        ["data_shortened cases/a.txt new 2->1 lines"]
    );
}

#[test]
fn a_configuration_that_was_deleted_still_says_what_was_compared() {
    let before: Files = &[
        (SETTINGS, "assertions = [\"ensure\"]\n"),
        ("a.rs", "fn a() {\n    ensure!(x);\n}\n"),
    ];
    let repo = Repo::changed(before, &[("a.rs", "fn a() {}\n")]);
    assert_eq!(
        repo.findings_without_lines(),
        ["fewer_assertions a a.rs new 1->0 assertions"]
    );
}

#[test]
fn what_only_the_older_configuration_names_is_pointed_out_where_it_decides_something() {
    let before = "test_attributes = [\"scenario\"]\nassertions = [\"ensure\"]\ntest_data = [\"*.txt\", \"*.csv\"]\n\
        python.files = [\"c.py\"]\n[shell]\nfiles = [\"*.sh\"]\n[shell.helpers]\n\"a.sh\" = [\"run\", \"unused\"]\n";
    let after = "test_data = [\"*.csv\"]\n";
    let files = [
        ("a.sh", "run a\n"),
        ("b.sh", ""),
        ("c.py", ""),
        ("d.txt", ""),
        ("e.csv", ""),
    ];
    let with = |settings| {
        let files = files.into_iter().chain([(SETTINGS, settings)]);
        files.collect::<Vec<_>>()
    };
    let repo = Repo::changed(&with(before), &with(after));
    assert_eq!(repo.findings(), NONE);
    let only = |what: &str| format!("note: only the older configuration names {what}");
    assert_eq!(
        notes(&repo),
        [
            CHANGED.to_owned(),
            only("scenario, which was looked for all the same"),
            only("ensure, which was looked for all the same"),
            only("*.txt, and files compared for that: 1"),
            only("c.py, and files compared for that: 1"),
            only("*.sh, and files compared for that: 2"),
            only("a.sh, and files compared for that: 1"),
            only("the helper run, and files compared with it: 1"),
        ]
    );
}

#[test]
fn a_configuration_that_says_the_same_in_other_words_has_dropped_nothing() {
    let settings = [
        "shell.helpers.\"a.sh\" = [\"run\"]\n",
        "shell.helpers.\"*.sh\" = [\"run\"]\n",
    ];
    let repo = repo(settings, "a.sh", ["run a\n", "run a\n"]);
    assert_eq!(notes(&repo), [CHANGED]);
}

#[test]
fn a_file_that_is_newly_excluded_is_compared_with_what_it_was() {
    let settings = [
        "exclude = [\"old/**\"]\n",
        "exclude = [\"old/**\", \"*.rs\", \"*.md\", \"*.toml\"]\n",
    ];
    let test = "#[test]\nfn a() {}\n";
    let both = |settings, source| {
        [
            (SETTINGS, settings),
            ("a.rs", source),
            ("b/b.rs", ""),
            ("a.md", ""),
        ]
    };
    let old = [
        (SETTINGS, settings[0]),
        ("old/c.rs", test),
        ("a.rs", test),
        ("b/b.rs", ""),
        ("a.md", ""),
    ];
    let repo = Repo::changed(&old, &both(settings[1], ""));
    assert_eq!(
        repo.findings_without_lines(),
        ["test_vanished a a.rs old 1->0 tests"]
    );
    let counted = "note: *.rs is newly excluded, and files compared all the same: 2";
    assert_eq!(notes(&repo), [CHANGED, counted]);
}

#[test]
fn a_file_that_is_newly_excluded_and_otherwise_as_it_was_has_lost_nothing() {
    let test = "#[test]\nfn a() {}\n";
    assert_eq!(
        lost(["", "exclude = [\"a.rs\"]\n"], "a.rs", [test, test]),
        NONE
    );
}

#[test]
fn a_file_can_be_excluded_by_the_change_that_brings_it() {
    let brings = |settings: [&str; 2]| {
        let after = [(SETTINGS, settings[1]), ("broken.rs", "fn broken(")];
        Repo::changed(&[(SETTINGS, settings[0])], &after)
    };
    assert_eq!(brings(["", "exclude = [\"broken.rs\"]\n"]).findings(), NONE);
    assert_eq!(brings(["exclude = [\"broken.rs\"]\n", ""]).run().code, 2);
}

/// Nothing was loosened there, and the older revision may hold much that was never to be compared.
#[test]
fn where_the_older_revision_has_no_configuration_the_one_there_is_counts() {
    let settings = (SETTINGS, "exclude = [\"vendor/**\"]\n");
    let repo = Repo::changed(&[("vendor/a.rs", "fn broken(")], &[settings]);
    assert_eq!(repo.findings(), NONE);
    assert_eq!(
        notes(&repo),
        [format!(
            "{CHANGED}, which has none, so it was used for both"
        )]
    );
}

#[test]
fn an_older_configuration_that_cannot_be_read_is_an_error_that_names_it() {
    let run = repo(["exclude = [", ""], "a.rs", ["", ""]).run();
    assert_eq!((run.code, run.stdout.as_str()), (2, ""));
    assert!(
        run.stderr.contains("testloss.toml in HEAD"),
        "{}",
        run.stderr
    );
    let mut repo = Repo::new(&[]);
    repo.write(SETTINGS, b"# \xff\n");
    repo.commit();
    repo.write(SETTINGS, "");
    let run = repo.run();
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("testloss.toml in HEAD"),
        "{}",
        run.stderr
    );
}

/// Both read the calls without complaint, so nothing else would show that the cases are gone.
#[test]
fn a_file_is_read_in_the_language_it_had_in_each_revision() {
    let of_shell = "shell.helpers.\"ci/*\" = [\"refuses\"]\n";
    let of_python = "python.files = [\"ci/*\"]\n";
    let calls = "refuses --verbose\nrefuses --quiet\n";
    let test = "def test_a():\n    assert x\n";
    let cases = [
        "test_vanished refuses --verbose ci/a old 1->0 tests",
        "test_vanished refuses --quiet ci/a old 1->0 tests",
    ];
    for now in [test, ""] {
        assert_eq!(lost([of_shell, of_python], "ci/a", [calls, now]), cases);
    }
    assert_eq!(
        lost([of_python, of_shell], "ci/a", [test, calls]),
        ["test_vanished test_a ci/a old 1->0 tests"]
    );
    let repo = repo([of_shell, of_python], "ci/a", [calls, ""]);
    let only = "note: only the older configuration names ci/*, and files compared for that: 1";
    assert!(
        notes(&repo).contains(&only.to_owned()),
        "{:?}",
        notes(&repo)
    );
}
