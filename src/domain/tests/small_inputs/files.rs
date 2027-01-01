//! Snapshots, test data, and the files that take each other in.

use super::{WAYS, each_two, function, lists};
use crate::domain::files::{File, data, snapshot_body, snapshots};
use crate::domain::function::{Ignored, LeftOut};
use crate::domain::source::{ByFile, Part, Source, functions, taken_in};
use crate::domain::tests::taken_in::when;

#[test]
fn every_small_text_keeps_the_contract_of_the_snapshot_header() {
    let texts = lists(b"-\na", 9);
    for text in &texts {
        snapshot_body(text);
    }
    assert_eq!(texts.len(), 29_524);
    let lines = [
        "---\n",
        "source: a\n",
        "info:\n",
        "  a: b\n",
        "a: b\n",
        "\n",
    ];
    let texts = lists(&lines, 5);
    for text in &texts {
        snapshot_body(text.concat().as_bytes());
    }
    assert_eq!(texts.len(), 9_331);
}

#[test]
fn every_two_small_folders_keep_the_contract_of_their_losses() {
    let mut folders = Vec::new();
    for contents in lists(&["", "x\n", "x\ny\n"], 3) {
        let files = contents.iter().zip(["a", "b", "c"]);
        folders.push(
            files
                .map(|(content, path)| File {
                    path: path.to_owned(),
                    content: content.as_bytes().to_vec(),
                })
                .collect::<Vec<_>>(),
        );
    }
    let seen = each_two(&folders, |before, after| {
        let before: Vec<_> = before.iter().collect();
        // The other way round too, so that the first files are not always the ones that stay.
        for after in [
            after.iter().collect::<Vec<_>>(),
            after.iter().skip(1).collect(),
        ] {
            snapshots(&before, &after);
            data(&before, &after);
        }
    });
    assert_eq!(seen, 40 * 40);
}

#[test]
fn every_two_small_contents_keep_the_contracts_of_the_files() {
    let file = |content: &Vec<u8>| File {
        path: "a".to_owned(),
        content: content.clone(),
    };
    let mut contents = lists(b"\0\r\na", 3);
    // The same behind each mark that a text can begin with.
    for mark in [&b"\xff\xfe"[..], b"\xfe\xff", b"\xef\xbb\xbf"] {
        let plain = lists(b"\0\na", 2).into_iter();
        contents.extend(plain.map(|content| [mark, &content].concat()));
    }
    let contents: Vec<_> = contents.iter().map(file).collect();
    let seen = each_two(&contents, |before, after| {
        snapshots(&[before], &[after]);
        data(&[before], &[after]);
    });
    assert_eq!(seen, 124 * 124);
}

/// Three files, each of which takes in each other one always, under a condition, or not at all.
#[test]
fn every_way_three_files_take_each_other_in_keeps_the_contracts() {
    const FILES: [&str; 3] = ["a", "b", "c"];
    let left_out = |ignored| LeftOut {
        ignored,
        because: String::new(),
    };
    let ways = [None, Some(Ignored::Never), Some(Ignored::Sometimes)];
    let graphs: Vec<_> = lists(&ways, 6)
        .into_iter()
        .filter(|ways| ways.len() == 6)
        .collect();
    for graph in &graphs {
        let mut ways = graph.iter();
        // From a root the other one of the two stands there.
        let third = |one, two| FILES.into_iter().find(|file| ![one, two].contains(file));
        let sources = FILES.map(|file| Source {
            file: file.to_owned(),
            functions: vec![function(file, true, &["x"])],
            parts: FILES
                .iter()
                .filter(|other| **other != file)
                .zip(&mut ways)
                .filter_map(|(other, way)| {
                    way.map(|ignored| Part {
                        places: vec!["none".to_owned(), (*other).to_owned()],
                        places_from_root: third(file, *other)
                            .into_iter()
                            .map(str::to_owned)
                            .collect(),
                        is_like_a_root: false,
                        when: when(ignored),
                        because: String::new(),
                    })
                })
                .collect(),
        });
        for ignored in WAYS {
            for others in [&[][..], &[("b", Ignored::Never)], &[("c", Ignored::Always)]] {
                let roots = others.iter().copied().chain([("a", ignored)]);
                let roots: ByFile = roots
                    .map(|(file, ignored)| (file.to_owned(), left_out(ignored)))
                    .collect();
                functions(sources.to_vec(), &taken_in(&sources, &roots));
            }
        }
    }
    assert_eq!(graphs.len(), 729);
}
