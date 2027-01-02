//! What is like something else.

use super::{function, lists};
use crate::domain::function::Function;
use crate::domain::likeness::Lexicon;
use crate::domain::successors::successors;

#[test]
fn every_few_short_texts_keep_the_contracts_of_the_lexicon() {
    let texts = lists(&["a", "b_1", "c"], 4).into_iter();
    let texts: Vec<_> = texts.map(|words| words.join(", ")).collect();
    let pieces: Vec<_> = texts.iter().map(String::as_str).collect();
    for least in [1, 50, 66, 67, 80, 90, 100] {
        let lexicon = Lexicon::of(&pieces, least);
        for code in &texts {
            lexicon.alike(code);
        }
    }
    assert_eq!(texts.len(), 121);
}

/// The call of a helper, and for the last one a test that has the words of a call in its name.
fn calls() -> Vec<Function> {
    let arguments = [
        &["a b c d", "l"][..],
        &["a b c e", "l"],
        &["a b c d", "m"],
        &["x", "l"],
        &["x", "m"],
        &[],
    ];
    let call = |arguments: &&[&str]| {
        let words = ["run"]
            .iter()
            .chain(*arguments)
            .map(|word| (*word).to_owned());
        let words: Vec<_> = words.collect();
        Function {
            name: words.join(" "),
            words,
            ..function("", true, &[])
        }
    };
    let titled = Function {
        name: "run a b c d l".to_owned(),
        words: Vec::new(),
        ..function("", true, &[])
    };
    arguments.iter().map(call).chain([titled]).collect()
}

/// What stands in both trees is neither gone nor new.
#[test]
fn every_few_calls_keep_the_contracts_of_their_successors() {
    let trees = lists(&calls(), 2).into_iter();
    let trees: Vec<_> = trees
        .filter(|tree| tree.len() < 2 || tree[0] != tree[1])
        .collect();
    for before in &trees {
        for after in &trees {
            let only = |tree: &'static str| match tree {
                "before" => before
                    .iter()
                    .filter(|call| !after.contains(call))
                    .collect::<Vec<_>>(),
                _ => after.iter().filter(|call| !before.contains(call)).collect(),
            };
            successors(&only("before"), &only("after"), (before, after));
        }
    }
    assert_eq!(trees.len(), 50);
}
