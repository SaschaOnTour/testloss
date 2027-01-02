//! Calls of a helper that are there with other words.

use super::super::support::Repo;
use super::SETTINGS;

/// The findings without their places: the kind, and the call with what it became.
fn became(before: &[&str], after: &[&str]) -> Vec<String> {
    let tree = |calls: &[&str]| calls.join("\n") + "\n";
    let (before, after) = (tree(before), tree(after));
    let (before, after) = (("a-tests.sh", &*before), ("a-tests.sh", &*after));
    let text = Repo::changed(&[before, SETTINGS], &[after, SETTINGS])
        .run()
        .stdout;
    let lines = text.lines().filter_map(|line| line.strip_prefix("  "));
    let lines = lines.filter(|line| line.starts_with("run") || line.starts_with("into: "));
    let lines = lines.map(|line| line.split(" (a-tests").next().unwrap_or(line).to_owned());
    lines.collect()
}

/// No argument is the same, or other calls have it too.
#[test]
fn a_call_with_most_of_its_words_is_the_old_one() {
    let other = "run pass \"ls\"";
    assert_eq!(
        became(
            &["run pass \"git push -f origin main\"", other],
            &["run block \"git push -f origin main now\"", other]
        ),
        [
            "run pass \"git push -f origin main\": case changed",
            "into: run block \"git push -f origin main now\""
        ]
    );
    // Of ten words in both together eight have a counterpart, and then only six.
    let old = "run \"a b c d\"";
    assert_eq!(became(&[old], &["run \"a b c e\""]).len(), 2);
    assert_eq!(
        became(&[old], &["run \"a b f e\""]),
        ["run \"a b c d\": test vanished"]
    );
    // Of 43 words 34 have a counterpart, which is a little too little.
    let call = |own: &str| format!("run \"a b c d e f g h i j k l m n o p {own}\"");
    let now = call("5 6 7 8 9");
    assert_eq!(became(&[&call("1 2 3 4")], &[&now]).len(), 1);
}

#[test]
fn a_new_call_stands_for_one_old_one_and_for_the_most_alike() {
    assert_eq!(
        became(
            &["run \"a b c d e 1\"", "run \"a b c d e 2\""],
            &["run \"a b c d e 3\""]
        ),
        [
            "run \"a b c d e 1\": case changed",
            "into: run \"a b c d e 3\"",
            "run \"a b c d e 2\": test vanished"
        ]
    );
    assert_eq!(
        became(
            &["run \"a b c d e f\""],
            &["run \"a b c d x f\"", "run \"a b c d e f g\""]
        )[1],
        "into: run \"a b c d e f g\""
    );
    // What shares an argument that nobody else has goes before what only has more of the words.
    assert_eq!(
        became(
            &["run \"a b c d e f\" label"],
            &[
                "run \"a b c d e f\" other",
                "run \"x y\" label",
                "run \"a b c d e f\" third"
            ]
        )[1],
        "into: run \"x y\" label"
    );
}

#[test]
fn of_two_old_calls_the_one_with_an_argument_of_its_own_gets_the_new_one() {
    let stays = "run \"a b c d e\" third";
    assert_eq!(
        became(
            &["run \"a b c d e\" other", "run \"x y\" label", stays],
            &["run \"a b c d e\" label", stays]
        ),
        [
            "run \"a b c d e\" other: test vanished",
            "run \"x y\" label: case changed",
            "into: run \"a b c d e\" label"
        ]
    );
}

/// The results and the labels are both arguments of their own, so each new call shares one with each old one.
#[test]
fn of_two_calls_whose_results_changed_places_each_is_known_by_its_label() {
    let calls = |of_a: &str, of_b: &str| {
        let a = format!("run {of_a} \"delete the temporary folder\"");
        [a, format!("run {of_b} \"overwrite the local file\"")]
    };
    let (before, after) = (calls("pass", "block"), calls("block", "pass"));
    let [before, after] = [&before, &after].map(|all| all.each_ref().map(String::as_str));
    assert_eq!(
        became(&before, &after),
        [
            format!("{}: case changed", before[0]),
            format!("into: {}", after[0]),
            format!("{}: case changed", before[1]),
            format!("into: {}", after[1]),
        ]
    );
}

#[test]
fn of_two_that_share_an_argument_with_the_new_one_the_more_alike_gets_it() {
    assert_eq!(
        became(
            &["run alpha \"a b c\"", "run beta \"d e f g h i j\""],
            &["run alpha \"d e f g h i j\""]
        ),
        [
            "run alpha \"a b c\": test vanished",
            "run beta \"d e f g h i j\": case changed",
            "into: run alpha \"d e f g h i j\""
        ]
    );
    // Neither of the two has eight of ten words.
    assert_eq!(
        became(
            &["run alpha \"a b c d e\""],
            &["run alpha \"z\"", "run zeta \"a b c d e\" f g h"]
        )[1],
        "into: run zeta \"a b c d e\" f g h"
    );
}

/// The one with the same argument has no word in common with the new one, and the other one has them all.
#[test]
fn what_shares_an_argument_goes_first_however_little_else_is_the_same() {
    let settings = (
        "testloss.toml",
        "shell.helpers.\"a-tests.sh\" = [\"run\", \"try\"]\n",
    );
    let repo = Repo::changed(
        &[settings, ("a-tests.sh", "run \"-+\"\ntry \"--\"\n")],
        &[settings, ("a-tests.sh", "run \"--\"\n")],
    );
    let text = repo.run().stdout;
    assert!(text.contains("run \"-+\": test vanished"), "{text}");
}

/// The first two share an argument of their own with the new one, and the last two only most of its words.
#[test]
fn of_two_old_calls_the_more_alike_gets_the_new_one_whatever_it_is_called() {
    let push =
        |result: &str, what: &str| format!("run {result} \"git push --force origin {what}\"");
    let words = |own: &str| format!("run \"a b c d e f g h {own}\"");
    for (less, more, now) in [
        (push("block", "a-b"), push("pass", "c"), push("block", "c")),
        (
            push("reject", "a-b"),
            push("pass", "c"),
            push("reject", "c"),
        ),
        (words("1 2"), words("3 4"), words("3 5")),
        (words("6 7"), words("3 4"), words("3 5")),
    ] {
        for before in [[&*less, &more], [&more, &less]] {
            let mut said = became(&before, &[&now]);
            let gone = said.iter().position(|line| line.ends_with("vanished"));
            assert_eq!(said.remove(gone.unwrap()), format!("{less}: test vanished"));
            assert_eq!(
                said,
                [format!("{more}: case changed"), format!("into: {now}")]
            );
        }
    }
}
