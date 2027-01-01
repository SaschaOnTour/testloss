//! Programs made at random, run with every decision there could be, and written down in each language:
//! only the assertions that no run gets to are lost (INV-13).

use proptest::prelude::*;

use super::super::support::Repo;
use super::condition::{Condition, condition};
use super::config;

#[derive(Clone, Debug)]
enum Step {
    Assertion,
    Return,
    /// Of the loop around it. Where there is none it is left out.
    Break,
    Continue,
    Choice(Condition, Vec<Step>, Vec<Step>),
    Loop(Condition, Vec<Step>),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let one = prop_oneof![
        3 => Just(Step::Assertion),
        1 => Just(Step::Return),
        1 => Just(Step::Break),
        1 => Just(Step::Continue),
    ];
    let one = one.prop_recursive(3, 12, 3, |inner| {
        let block = || prop::collection::vec(inner.clone(), 1..4);
        let choice = (condition(), block(), block());
        prop_oneof![
            choice.prop_map(|(condition, then, other)| Step::Choice(condition, then, other)),
            (condition(), block()).prop_map(|(condition, body)| Step::Loop(condition, body)),
        ]
    });
    prop::collection::vec(one, 1..5)
}

/// How a block was left.
enum End {
    Through,
    Return,
    Break,
    Continue,
    /// A loop went round more often than is watched.
    Never,
}

/// One run through a program. What is open is decided by the list, and by `false` behind its end.
struct Run<'r> {
    decisions: &'r mut Vec<bool>,
    made: usize,
    /// The assertions it got to, by their order in the program.
    reached: &'r mut Vec<bool>,
}

/// No round of a loop can do what neither of two can.
const ROUNDS: usize = 2;

impl Run<'_> {
    fn decide(&mut self) -> bool {
        if self.made == self.decisions.len() {
            self.decisions.push(false);
        }
        self.made += 1;
        self.decisions[self.made - 1]
    }

    fn holds(&mut self, condition: &Condition) -> bool {
        condition.holds(&mut |_| self.decide())
    }

    /// Runs the block, whose first assertion has the number `first`.
    fn block(&mut self, steps: &[Step], mut first: usize) -> End {
        for step in steps {
            let end = self.step(step, first);
            if !matches!(end, End::Through) {
                return end;
            }
            first += assertions(std::slice::from_ref(step));
        }
        End::Through
    }

    fn step(&mut self, step: &Step, first: usize) -> End {
        match step {
            Step::Assertion => {
                self.reached[first] = true;
                End::Through
            }
            Step::Return => End::Return,
            Step::Break => End::Break,
            Step::Continue => End::Continue,
            Step::Choice(condition, then, other) => {
                if self.holds(condition) {
                    self.block(then, first)
                } else {
                    self.block(other, first + assertions(then))
                }
            }
            Step::Loop(condition, body) => self.rounds(condition, body, first),
        }
    }

    fn rounds(&mut self, condition: &Condition, body: &[Step], first: usize) -> End {
        for _ in 0..ROUNDS {
            if !self.holds(condition) {
                return End::Through;
            }
            match self.block(body, first) {
                End::Through | End::Continue => {}
                End::Break => return End::Through,
                end => return end,
            }
        }
        if self.holds(condition) {
            End::Never
        } else {
            End::Through
        }
    }
}

fn assertions(steps: &[Step]) -> usize {
    let each = steps.iter().map(|step| match step {
        Step::Assertion => 1,
        Step::Choice(_, then, other) => assertions(then) + assertions(other),
        Step::Loop(_, body) => assertions(body),
        _ => 0,
    });
    each.sum()
}

/// How many assertions some run gets to, over each way to decide what is open. `None` if those are more
/// than can be tried.
fn reached(steps: &[Step]) -> Option<usize> {
    const TRIED: usize = 20_000;
    let mut reached = vec![false; assertions(steps)];
    let mut decisions = Vec::new();
    for _ in 0..TRIED {
        let mut run = Run {
            decisions: &mut decisions,
            made: 0,
            reached: &mut reached,
        };
        run.block(steps, 0);
        let made = run.made;
        decisions.truncate(made);
        // The next way: the last `false` becomes a `true`, and what came behind it is open again.
        while decisions.pop_if(|decision| *decision).is_some() {}
        let Some(last) = decisions.last_mut() else {
            return Some(reached.iter().filter(|is_reached| **is_reached).count());
        };
        *last = true;
    }
    None
}

/// The steps without a `break` or `continue` that stands in no loop.
fn valid(steps: &[Step], in_loop: bool) -> Vec<Step> {
    let steps = steps.iter().filter_map(|step| match step {
        Step::Break | Step::Continue if !in_loop => None,
        Step::Choice(condition, then, other) => Some(Step::Choice(
            condition.clone(),
            valid(then, in_loop),
            valid(other, in_loop),
        )),
        Step::Loop(condition, body) => Some(Step::Loop(condition.clone(), valid(body, true))),
        other => Some(other.clone()),
    });
    steps.collect()
}

/// How a language writes such a program down.
struct Language {
    file: &'static str,
    /// The test around the body.
    test: fn(&str) -> String,
    words: [&'static str; 4],
    condition: fn(&Condition) -> String,
    choice: fn(&str, &str, &str) -> String,
    repeat: fn(&str, &str) -> String,
}

impl Language {
    fn block(&self, steps: &[Step]) -> String {
        let [assertion, leave, stop, go_on] = self.words;
        let steps = steps.iter().map(|step| match step {
            Step::Assertion => assertion.to_owned(),
            Step::Return => leave.to_owned(),
            Step::Break => stop.to_owned(),
            Step::Continue => go_on.to_owned(),
            Step::Choice(condition, then, other) => (self.choice)(
                &(self.condition)(condition),
                &self.block(then),
                &self.block(other),
            ),
            Step::Loop(condition, body) => {
                (self.repeat)(&(self.condition)(condition), &self.block(body))
            }
        });
        steps.collect()
    }

    fn check(&self, steps: &[Step]) -> Result<(), TestCaseError> {
        let steps = valid(steps, false);
        let all = assertions(&steps);
        let reached = reached(&steps);
        prop_assume!(reached.is_some());
        let plain = self.block(&vec![Step::Assertion; all]);
        let [old, new] = [plain, self.block(&steps)].map(|body| (self.test)(&body));
        let found = Repo::changed(&[(self.file, &old)], &[(self.file, &new)]).findings();
        let lost = reached.filter(|reached| *reached < all);
        let expected = lost.map(|reached| format!("new {all}->{reached} assertions"));
        let found: Vec<_> = found
            .iter()
            .filter_map(|finding| finding.split_once(":1 ").or(finding.split_once(":2 ")))
            .map(|(_, what)| what.to_owned())
            .collect();
        prop_assert_eq!(found, Vec::from_iter(expected), "{}", new);
        Ok(())
    }
}

fn indented(block: &str) -> String {
    let block = if block.is_empty() { "pass\n" } else { block };
    let lines = block.lines().map(|line| format!("    {line}\n"));
    lines.collect()
}

const RUST: Language = Language {
    file: "a.rs",
    test: |body| format!("#[test]\nfn a() {{\n{body}}}\n"),
    words: ["assert!(y);\n", "return;\n", "break;\n", "continue;\n"],
    condition: |one| one.written(["true", "false", "!", " && ", " || "], ["(", ")"]),
    choice: |condition, then, other| format!("if {condition} {{\n{then}}} else {{\n{other}}}\n"),
    repeat: |condition, body| format!("while {condition} {{\n{body}}}\n"),
};

const PYTHON: Language = Language {
    file: "test_a.py",
    test: |body| format!("def test_a():\n{}", indented(body)),
    words: ["assert y\n", "return\n", "break\n", "continue\n"],
    condition: |one| one.written(["True", "False", "not ", " and ", " or "], ["(", ")"]),
    choice: |condition, then, other| {
        let [then, other] = [then, other].map(indented);
        format!("if {condition}:\n{then}else:\n{other}")
    },
    repeat: |condition, body| format!("while {condition}:\n{}", indented(body)),
};

const SHELL: Language = Language {
    file: "a-test.sh",
    test: |body| format!("test_a() {{\n:\n{body}}}\n"),
    words: ["assert_y\n", "return\n", "break\n", "continue\n"],
    condition: |one| one.written(["true", "false", "! ", " && ", " || "], ["{ ", "; }"]),
    choice: |condition, then, other| format!("if {condition}; then\n:\n{then}else\n:\n{other}fi\n"),
    repeat: |condition, body| format!("while {condition}; do\n:\n{body}done\n"),
};

proptest! {
    #![proptest_config(config())]

    #[test]
    fn only_what_no_run_of_a_rust_test_gets_to_is_lost(steps in steps()) {
        RUST.check(&steps)?;
    }

    #[test]
    fn only_what_no_run_of_a_python_test_gets_to_is_lost(steps in steps()) {
        PYTHON.check(&steps)?;
    }

    #[test]
    fn only_what_no_run_of_a_shell_test_gets_to_is_lost(steps in steps()) {
        SHELL.check(&steps)?;
    }
}
