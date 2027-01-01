//! Snapshots and test data (INV-12).

use super::support::{Files, Repo};

const NONE: [&str; 0] = [];

fn snapshot(line: usize, body: &str) -> String {
    format!("---\nsource: src/lib.rs\nassertion_line: {line}\n---\n{body}\n")
}

fn changed(before: Files, after: Files) -> Vec<String> {
    Repo::changed(before, after).findings()
}

/// Changes files under `data`, which the configuration calls test data.
fn data(before: Files, after: Files) -> Vec<String> {
    let settings = ("testloss.toml", "test_data = [\"data/**\"]\n");
    changed(
        &[&[settings], before].concat(),
        &[&[settings], after].concat(),
    )
}

#[test]
fn a_changed_snapshot_is_reported() {
    assert_eq!(
        changed(
            &[("src/snapshots/a.snap", &snapshot(1, "one"))],
            &[("src/snapshots/a.snap", &snapshot(1, "two"))]
        ),
        ["snapshot_changed src/snapshots/a.snap new"]
    );
}

#[test]
fn a_deleted_snapshot_is_reported() {
    assert_eq!(
        changed(
            &[("a.snap", &snapshot(1, "one")), ("b.snap", "two")],
            &[("b.snap", "two")]
        ),
        ["snapshot_deleted a.snap old"]
    );
}

#[test]
fn a_snapshot_that_moved_or_has_another_header_is_no_loss() {
    assert_eq!(
        changed(
            &[
                ("a.snap", &snapshot(1, "one")),
                ("b.snap", &snapshot(5, "two"))
            ],
            &[
                ("c.snap", &snapshot(1, "one")),
                ("b.snap", &snapshot(9, "two"))
            ]
        ),
        NONE
    );
}

#[test]
fn one_new_snapshot_does_not_stand_for_two_old_ones() {
    assert_eq!(
        changed(
            &[("a.snap", "one"), ("b.snap", "one")],
            &[("c.snap", "one")]
        ),
        ["snapshot_deleted b.snap old"]
    );
}

#[test]
fn a_rule_in_the_body_of_a_snapshot_belongs_to_the_body() {
    let body = |first: &str| snapshot(1, &format!("{first}\n---\nend"));
    assert_eq!(
        changed(&[("a.snap", &body("abc"))], &[("a.snap", &body("bbc"))]),
        ["snapshot_changed a.snap new"]
    );
}

#[test]
fn deleted_test_data_is_reported() {
    assert_eq!(
        data(
            &[("data/a.json", "{}"), ("data/b.txt", "b")],
            &[("data/b.txt", "b")]
        ),
        ["data_deleted data/a.json old"]
    );
}

#[test]
fn moved_test_data_is_no_loss() {
    assert_eq!(
        data(&[("data/a.json", "{}")], &[("data/deep/a.json", "{}")]),
        NONE
    );
}

#[test]
fn a_changed_line_of_test_data_counts_and_a_moved_or_added_one_does_not() {
    let lines = |after: &str| data(&[("data/a.txt", "a\nb\nb\nc\n")], &[("data/a.txt", after)]);
    assert_eq!(lines("c\nb\nnew\nb\na\n"), NONE);
    assert_eq!(lines("a\r\nb\r\nb\r\nc"), NONE);
    assert_eq!(
        lines("a\nb\nB\nc\n"),
        ["data_shortened data/a.txt new 4->3 lines"]
    );
}

#[test]
fn binary_test_data_has_no_lines_to_lose() {
    let mut repo = Repo::new(&[("testloss.toml", "test_data = [\"data/**\"]\n")]);
    repo.write("data/a.bin", b"\0\xff\n\xfe\n");
    repo.commit();
    repo.write("data/a.bin", b"\0\xff\n");
    assert_eq!(repo.findings(), NONE);
}

/// `\xe4` is how older editors write `ä`, and no UTF-8.
/// Three bytes at its beginning make no text of it.
#[test]
fn binary_test_data_stays_so_behind_a_mark() {
    let binary = |last: &str| format!("\u{feff}a\0b\n{last}\n");
    assert_eq!(
        data(&[("data/a", &binary("c"))], &[("data/a", &binary("d"))]),
        NONE
    );
}

#[test]
fn a_text_in_another_encoding_has_lines_too() {
    let mut repo = Repo::new(&[("testloss.toml", "test_data = [\"data/**\"]\n")]);
    repo.write("data/a.txt", b"b\xe4r\none\ntwo\n");
    repo.commit();
    repo.write("data/a.txt", b"b\xf6r\r\none\r\n");
    let lost = ["data_shortened data/a.txt new 3->1 lines"];
    assert_eq!(repo.findings(), lost);
}

/// Writes a text in some encoding.
type Writer<'a> = &'a dyn Fn(&str) -> Vec<u8>;

/// The mark at the beginning names the encoding, and every other byte of a text like this is zero.
#[test]
fn a_text_in_utf_16_has_lines_too() {
    let little = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        [0xff, 0xfe].into_iter().chain(units).collect()
    };
    let big = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_be_bytes);
        [0xfe, 0xff].into_iter().chain(units).collect()
    };
    let marked = |text: &str| [b"\xef\xbb\xbf", text.as_bytes()].concat();
    let plain = |text: &str| text.as_bytes().to_vec();
    let findings = |old: &[u8], new: &[u8]| {
        let mut repo = Repo::new(&[("testloss.toml", "test_data = [\"data/**\"]\n")]);
        repo.write("data/a.txt", old);
        repo.commit();
        repo.write("data/a.txt", new);
        repo.findings()
    };
    let (old, new) = ("\u{e4}\r\nb\r\nc\r\n", "\u{e4}\nc\n");
    let writers: [Writer; 4] = [&little, &big, &marked, &plain];
    for before in writers {
        for after in writers {
            assert_eq!(
                findings(&before(old), &after(new)),
                ["data_shortened data/a.txt new 3->2 lines"]
            );
            assert_eq!(findings(&before(old), &after(old)), NONE);
        }
    }
}

#[test]
fn a_file_that_is_not_configured_is_not_test_data() {
    assert_eq!(changed(&[("data/a.json", "{}")], &[]), NONE);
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
        // Only a blank makes it an entry of the header.
        let [old, new] = [old, new].map(|snapshot| snapshot.replace(": ", ":"));
        assert_eq!(changed(&old, &new), snapshot_changed, "{key}");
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
