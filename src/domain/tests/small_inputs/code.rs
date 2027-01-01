//! How code ends, and which places of it are reached.

use std::hint::black_box;

use super::{each_two, lists};
use crate::domain::choice::{Ways, branches, of_branches};
use crate::domain::course::{Course, Follow};
use crate::domain::tests::choice::{each_way_by_itself, every_ways};
use crate::domain::tests::condition::conditions;
use crate::domain::tests::reach::{every_three, reach_of};

#[test]
fn every_short_choice_keeps_the_contracts_of_its_branches() {
    let all = every_ways();
    let ends = each_way_by_itself();
    let choices = lists(&all, 2);
    for conditions in &choices {
        branches(conditions);
        for body in &ends {
            of_branches(conditions, &vec![*body; conditions.len()], *body);
        }
    }
    let count = each_two(&all, |one, other| {
        for last in &ends {
            one.choice(*other, *last);
            one.repeats(*other, *last);
        }
        black_box((one.and(*other), one.or(*other), one.then(*other)));
        black_box((one.opposite(), one.truth(), one.without(*other)));
        black_box((one.leaves_out(true), one.leaves_out(false)));
    });
    assert_eq!((choices.len(), count), (1_057, 1_024));
}

#[test]
fn every_three_stretches_keep_the_contracts_of_what_is_reached() {
    let all = every_three();
    for stretches in &all {
        black_box(reach_of(stretches));
    }
    assert_eq!(all.len(), 6_144);
}

/// A piece of code that ends in these ways, with its place.
struct Piece {
    ways: Ways,
    place: usize,
}

/// Follows pieces that stand behind each other.
struct Reader(Course<usize>);

impl Follow<usize> for Reader {
    fn course(&mut self) -> &mut Course<usize> {
        &mut self.0
    }
}

impl Reader {
    fn follow(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            self.next(|| (piece.place, piece.place + 1), |_| piece.ways);
        }
    }
}

/// Some pieces, then the others by themselves in a stretch that is reached or not, and then all again.
#[test]
fn every_short_course_keeps_its_contracts() {
    let ends = each_way_by_itself();
    let piece = |(place, ways): (usize, &Ways)| Piece { ways: *ways, place };
    let courses: Vec<Vec<Piece>> = lists(&ends, 3)
        .iter()
        .map(|ways| ways.iter().enumerate().map(piece).collect())
        .collect();
    for pieces in &courses {
        for is_reached in [true, false] {
            let mut reader = Reader(Course::new());
            let (first, others) = pieces.split_at(pieces.len() / 2);
            reader.follow(first);
            let range = || (first.len(), pieces.len());
            reader.only_if(is_reached, range, |reader| {
                reader.alone(|reader| reader.follow(others))
            });
            reader.follow(pieces);
        }
    }
    assert_eq!(courses.len(), 400);
}

#[test]
fn every_two_small_conditions_keep_the_contracts_about_builds() {
    let conditions = conditions();
    for one in &conditions {
        black_box((one.truth(), one.leaves_out()));
    }
    let some: Vec<_> = conditions.iter().step_by(11).collect();
    let seen = each_two(&some, |one, other| {
        black_box((one.implies(other), one.how_often_in(other)));
    });
    assert_eq!(seen, some.len() * some.len());
}
