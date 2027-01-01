//! Conditions made at random, which every language can write down.

use proptest::prelude::*;

#[derive(Clone, Debug)]
pub(super) enum Condition {
    Constant(bool),
    /// One of a few that only the run or the build decides.
    Open(usize),
    Not(Box<Condition>),
    And(Box<Condition>, Box<Condition>),
    Or(Box<Condition>, Box<Condition>),
}

/// How many there are that are open.
pub(super) const OPEN: usize = 3;

pub(super) fn condition() -> impl Strategy<Value = Condition> {
    let one = prop_oneof![
        any::<bool>().prop_map(Condition::Constant),
        (0..OPEN).prop_map(Condition::Open)
    ];
    one.prop_recursive(2, 4, 2, |inner| {
        let two = (inner.clone(), inner.clone());
        prop_oneof![
            inner.prop_map(|one| Condition::Not(Box::new(one))),
            two.clone()
                .prop_map(|(one, other)| Condition::And(Box::new(one), Box::new(other))),
            two.prop_map(|(one, other)| Condition::Or(Box::new(one), Box::new(other))),
        ]
    })
}

impl Condition {
    pub(super) fn holds(&self, decide: &mut impl FnMut(usize) -> bool) -> bool {
        match self {
            Self::Constant(holds) => *holds,
            Self::Open(one) => decide(*one),
            Self::Not(one) => !one.holds(decide),
            Self::And(one, other) => one.holds(decide) && other.holds(decide),
            Self::Or(one, other) => one.holds(decide) || other.holds(decide),
        }
    }

    /// The condition with the words of a language for `true`, `false`, not, and, or.
    pub(super) fn written(&self, words: [&str; 5], brackets: [&str; 2]) -> String {
        let [holds, fails, not, and, or] = words;
        let inner = |one: &Self| one.written(words, brackets);
        let within = |text: String| format!("{}{text}{}", brackets[0], brackets[1]);
        match self {
            Self::Constant(true) => holds.to_owned(),
            Self::Constant(false) => fails.to_owned(),
            Self::Open(one) => format!("x{one}"),
            Self::Not(one) => format!("{not}{}", within(inner(one))),
            Self::And(one, other) => within(format!("{}{and}{}", inner(one), inner(other))),
            Self::Or(one, other) => within(format!("{}{or}{}", inner(one), inner(other))),
        }
    }

    /// As it stands in a `cfg(…)`.
    pub(super) fn of_a_build(&self) -> String {
        match self {
            Self::Constant(true) => "test".to_owned(),
            Self::Constant(false) => "any()".to_owned(),
            Self::Open(one) => format!("feature = \"x{one}\""),
            Self::Not(one) => format!("not({})", one.of_a_build()),
            Self::And(one, other) => format!("all({}, {})", one.of_a_build(), other.of_a_build()),
            Self::Or(one, other) => format!("any({}, {})", one.of_a_build(), other.of_a_build()),
        }
    }
}
