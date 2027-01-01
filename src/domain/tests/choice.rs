//! What is said of how code can end, held against every run there could be.

use super::small_inputs::lists;
use crate::domain::choice::{Ways, branches, of_branches};
use crate::domain::function::Ignored;

/// How one run ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    With(bool),
    Break,
    BreakOut,
    Leave,
}

const ENDS: [End; 5] = [
    End::With(true),
    End::With(false),
    End::Break,
    End::BreakOut,
    End::Leave,
];

/// All there are: each way in or not.
pub(super) fn every_ways() -> Vec<Ways> {
    let any = lists(&[true, false], ENDS.len()).into_iter();
    let any = any.filter(|picked| picked.len() == ENDS.len());
    let any = any.map(|picked| {
        let ends = ENDS.into_iter().zip(picked).filter(|(_, is_one)| *is_one);
        ways(&ends.map(|(end, _)| end).collect::<Vec<_>>())
    });
    any.collect()
}

/// Each way is handed on whatever others there are, so each by itself, none and all of them say as much of
/// what comes last as every set of them.
pub(super) fn each_way_by_itself() -> Vec<Ways> {
    let one = ENDS.iter().map(|end| ways(&[*end]));
    one.chain([ways(&[]), ways(&ENDS)]).collect()
}

fn ends(ways: Ways) -> Vec<End> {
    let is_one = |end: &End| match end {
        End::With(holds) => *holds && ways.holds() || !holds && ways.fails(),
        End::Break => ways.breaks(),
        End::BreakOut => ways.or_those_of(Ways::BREAKS_OUT) == ways,
        End::Leave => ways.leaves(),
    };
    ENDS.into_iter().filter(is_one).collect()
}

fn ways(ends: &[End]) -> Ways {
    let ways = ends.iter().map(|end| match end {
        End::With(holds) => Ways::from(*holds),
        End::Break => Ways::BREAKS,
        End::BreakOut => Ways::BREAKS_OUT,
        End::Leave => Ways::LEAVES,
    });
    ways.fold(Ways::NONE, Ways::or_those_of)
}

fn value(end: End) -> Option<bool> {
    match end {
        End::With(holds) => Some(holds),
        _ => None,
    }
}

/// The ways of `run`, which goes from the end of the first to that of what runs behind it.
fn in_every_run(first: Ways, run: impl Fn(bool) -> Vec<End>) -> Ways {
    let ends = ends(first).into_iter();
    let ends = ends.flat_map(|end| value(end).map_or_else(|| vec![end], &run));
    ways(&ends.collect::<Vec<_>>())
}

#[test]
fn two_pieces_end_as_their_runs_do() {
    for first in every_ways() {
        for next in every_ways() {
            let behind = |runs: bool, otherwise: bool| {
                if runs {
                    ends(next)
                } else {
                    vec![End::With(otherwise)]
                }
            };
            let and = in_every_run(first, |holds| behind(holds, false));
            assert_eq!(first.and(next), and, "{first:?} && {next:?}");
            let or = in_every_run(first, |holds| behind(!holds, true));
            assert_eq!(first.or(next), or, "{first:?} || {next:?}");
            let then = in_every_run(first, |_| ends(next));
            assert_eq!(first.then(next), then, "{first:?}; {next:?}");
            let others = ends(first)
                .into_iter()
                .filter(|end| !ends(next).contains(end));
            assert_eq!(first.without(next), ways(&others.collect::<Vec<_>>()));
            let both = ways(&[ends(first), ends(next)].concat());
            assert_eq!(first.or_those_of(next), both, "{first:?} {next:?}");
        }
    }
}

#[test]
fn a_choice_ends_as_the_branch_that_is_taken() {
    for condition in every_ways() {
        for then in every_ways() {
            for other in every_ways() {
                let run = |holds| ends(if holds { then } else { other });
                let taken = in_every_run(condition, run);
                assert_eq!(condition.choice(then, other), taken, "{condition:?}");
            }
        }
    }
}

/// The ends of a loop within its first rounds. None that comes later is new, since each round is like the
/// first.
fn rounds(condition: Ways, body: Ways, at_its_end: Ways, left: usize) -> Vec<End> {
    let behind_body = |end: End| match end {
        End::With(_) if left == 0 => Vec::new(),
        End::With(_) => rounds(condition, body, at_its_end, left - 1),
        End::Break => vec![End::With(true), End::With(false)],
        End::BreakOut => vec![End::Break, End::BreakOut],
        End::Leave => vec![End::Leave],
    };
    let behind = |end: End| match value(end) {
        Some(true) => ends(body).into_iter().flat_map(behind_body).collect(),
        Some(false) => ends(at_its_end),
        None => vec![end],
    };
    ends(condition).into_iter().flat_map(behind).collect()
}

#[test]
fn a_loop_ends_as_one_of_its_rounds_does() {
    for condition in every_ways() {
        for body in every_ways() {
            for at_its_end in every_ways() {
                let ended = ways(&rounds(condition, body, at_its_end, 2));
                assert_eq!(
                    condition.repeats(body, at_its_end),
                    ended,
                    "{condition:?} {body:?} {at_its_end:?}"
                );
            }
        }
    }
}

#[test]
fn what_is_certain_holds_in_every_run() {
    for ways in every_ways() {
        let values: Vec<_> = ends(ways).into_iter().filter_map(value).collect();
        assert_eq!(ways.passes(), !values.is_empty(), "{ways:?}");
        for wanted in [true, false] {
            let others = values.iter().filter(|value| **value != wanted).count();
            let left_out = match (values.len() - others, others) {
                (0, _) => Ignored::Always,
                (_, 0) => Ignored::Never,
                _ => Ignored::Sometimes,
            };
            assert_eq!(ways.leaves_out(wanted), left_out, "{ways:?} {wanted}");
            let is_certain = ways.truth() == Some(wanted);
            assert_eq!(is_certain, left_out == Ignored::Never, "{ways:?} {wanted}");
        }
        let opposite = in_every_run(ways, |holds| vec![End::With(!holds)]);
        assert_eq!(ways.opposite(), opposite, "{ways:?}");
    }
    assert_eq!([true, false].map(Ways::from), [Ways::HOLDS, Ways::FAILS]);
    assert_eq!(ends(Ways::ANY), [End::With(true), End::With(false)]);
    assert_eq!(ends(Ways::LEAVES), [End::Leave]);
    assert_eq!(ends(Ways::BREAKS), [End::Break]);
    assert_eq!(ends(Ways::BREAKS_OUT), [End::BreakOut]);
    assert_eq!(ends(Ways::NONE), []);
}

/// What an `if` runs in each of its runs: the conditions it asks, the branch it takes, and its end.
fn runs(conditions: &[Ways], bodies: &[Ways]) -> Vec<(usize, Option<usize>, End)> {
    let Some((first, others)) = conditions.split_first() else {
        return vec![(0, None, End::With(false))];
    };
    let later = runs(others, &bodies[1..]);
    let later = later
        .iter()
        .map(|(asked, taken, end)| (asked + 1, taken.map(|taken| taken + 1), *end));
    let runs = ends(*first).into_iter().flat_map(|end| match end {
        End::With(false) => later.clone().collect(),
        End::With(true) => {
            let ends = ends(bodies[0]).into_iter();
            ends.map(|end| (1, Some(0), end)).collect()
        }
        elsewhere => vec![(1, None, elsewhere)],
    });
    runs.collect()
}

/// How far something is left out that runs in these of the runs that went on.
fn left_out(runs: &[bool]) -> Ignored {
    match (runs.contains(&true), runs.contains(&false)) {
        (false, _) => Ignored::Always,
        (true, true) => Ignored::Sometimes,
        (true, false) => Ignored::Never,
    }
}

#[test]
fn an_if_runs_and_ends_as_its_branches_say() {
    let some = [
        Ways::HOLDS,
        Ways::FAILS,
        Ways::ANY,
        Ways::BREAKS,
        Ways::LEAVES,
        Ways::ANY.or_those_of(Ways::LEAVES),
    ];
    for conditions in lists(&some, 3) {
        // What a condition that leaves keeps out is no matter of the branch: the run has ended.
        let plain = vec![Ways::HOLDS; conditions.len()];
        let all = runs(&conditions, &plain);
        for (index, branch) in branches(&conditions).iter().enumerate() {
            let went_on = |asked: usize, end: End| asked > index || value(end).is_some();
            let asked: Vec<_> = all
                .iter()
                .filter(|(asked, _, end)| went_on(*asked, *end))
                .map(|(asked, ..)| *asked > index)
                .collect();
            assert_eq!(branch.condition, left_out(&asked), "{conditions:?} {index}");
            // One that left at this condition or before never came to choose.
            let chose = |asked: usize, end: End| asked > index + 1 || value(end).is_some();
            let taken: Vec<_> = all
                .iter()
                .filter(|(asked, _, end)| chose(*asked, *end))
                .map(|(_, taken, _)| *taken == Some(index))
                .collect();
            assert_eq!(branch.body, left_out(&taken), "{conditions:?} {index}");
        }
        for bodies in lists(&some, 3) {
            if bodies.len() == conditions.len() {
                let ends: Vec<_> = runs(&conditions, &bodies).iter().map(|run| run.2).collect();
                let ended = of_branches(&conditions, &bodies, Ways::FAILS);
                assert_eq!(ended, ways(&ends), "{conditions:?} {bodies:?}");
            }
        }
    }
}
