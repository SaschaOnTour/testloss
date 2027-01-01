//! Stretches of a source, held against a picture of it with one cell for each place.

use crate::domain::reach::Reach;

/// A stretch of a picture and those that stand in it.
pub(super) struct Stretch {
    from: usize,
    to: usize,
    is_reached: bool,
    within: Vec<Stretch>,
}

fn stretch(from: usize, to: usize, is_reached: bool, within: Vec<Stretch>) -> Stretch {
    Stretch {
        from,
        to,
        is_reached,
        within,
    }
}

fn paint(stretch: &Stretch, picture: &mut [bool]) {
    picture[stretch.from..stretch.to].fill(stretch.is_reached);
    for inner in &stretch.within {
        paint(inner, picture);
    }
}

/// Only what is not as it is around it is a stretch of its own.
fn note(stretch: &Stretch, reach: &mut Reach<usize>) {
    let is_another = stretch.is_reached != reach.is_reached();
    if is_another {
        reach.enter(stretch.from, stretch.is_reached);
    }
    for inner in &stretch.within {
        note(inner, reach);
    }
    if is_another {
        reach.leave(stretch.to);
    }
}

pub(super) fn reach_of(stretches: &[Stretch]) -> Reach<usize> {
    let mut reach = Reach::new();
    for stretch in stretches {
        note(stretch, &mut reach);
    }
    reach
}

/// Every way to put two stretches in a third or behind it, the empty ones included.
pub(super) fn every_three() -> Vec<Vec<Stretch>> {
    let mut all = Vec::new();
    for places in 0..4_usize.pow(4) {
        let mut cuts: Vec<_> = (0..4).map(|cut| places / 4_usize.pow(cut) % 4).collect();
        cuts.sort_unstable();
        for reached in 0..8 {
            let is_reached = |index: usize| reached >> index & 1 == 1;
            let first = || stretch(cuts[0], cuts[1], is_reached(0), Vec::new());
            let second = || stretch(cuts[2], cuts[3], is_reached(1), Vec::new());
            all.push(vec![stretch(0, 3, is_reached(2), vec![first(), second()])]);
            let deeper = stretch(
                cuts[0],
                cuts[3],
                is_reached(2),
                vec![stretch(cuts[1], cuts[2], is_reached(0), Vec::new())],
            );
            all.push(vec![deeper]);
            all.push(vec![first(), second()]);
        }
    }
    all
}

#[test]
fn the_innermost_stretch_says_whether_a_place_is_reached() {
    for stretches in every_three() {
        let mut picture = [true; 4];
        for stretch in &stretches {
            paint(stretch, &mut picture);
        }
        let reach = reach_of(&stretches);
        assert!(reach.is_reached());
        let reached = [0, 1, 2, 3].map(|place| reach.gets_to(place));
        assert_eq!(reached, picture);
    }
}
