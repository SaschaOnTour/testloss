//! What is drawn at random: tests, and what happens to them.

use proptest::prelude::*;

use super::{FILES, Fate, Stopped, Test};

fn fates() -> impl Strategy<Value = Fate> {
    prop_oneof![
        4 => Just(Fate::Kept),
        2 => Just(Fate::Moved),
        2 => Just(Fate::Renamed),
        2 => Just(Fate::Deleted),
        1 => Just(Fate::Weakened),
        1 => Just(Fate::Shortened),
        1 => Just(Fate::WithFewerCases),
        1 => Just(Fate::LeftEarly),
        1 => Just(Fate::Ignored),
        1 => Just(Fate::WithoutAttribute),
        1 => Just(Fate::WithoutShouldPanic),
    ]
}

prop_compose! {
    /// Few names, so that several tests share one.
    fn tests(first_id: usize, prefix: &'static str)(
        drawn in prop::collection::vec(
            (
                0..4_usize,
                0..FILES,
                any::<bool>(),
                prop::collection::vec(any::<bool>(), 1..4),
                1..4_usize,
                prop::bool::weighted(0.2),
                any::<bool>(),
            ),
            0..7,
        )
    ) -> Vec<Test> {
        let numbered = drawn.into_iter().enumerate();
        numbered.map(|(index, (name, file, should_panic, assertions, cases, is_ignored, is_moved_too))| Test {
            id: first_id + index,
            name: format!("{prefix}_{name}"),
            file,
            should_panic,
            stopped: if is_ignored { Stopped::ByMark } else { Stopped::No },
            has_attribute: true,
            assertions,
            cases,
            is_moved_too,
        }).collect()
    }
}

/// Two sets of tests, and what becomes of the first.
#[derive(Debug)]
pub(super) struct Change {
    pub(super) before: Vec<Test>,
    pub(super) fates: Vec<Fate>,
    pub(super) added: Vec<Test>,
    pub(super) turn: bool,
}

prop_compose! {
    pub(super) fn change()(
        before in tests(0, "case"),
        fates in prop::collection::vec(fates(), 7),
        added in tests(100, "added"),
        turn in any::<bool>(),
    ) -> Change {
        Change { before, fates, added, turn }
    }
}
