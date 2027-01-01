//! Which files the ones that a run begins at take in, and how each is left out (INV-13).

use crate::domain::condition::Condition;
use crate::domain::function::{Ignored, LeftOut};
use crate::domain::source::{ByFile, ByUse, For, Part, Source, is_complete, taken_in};

pub(super) fn left_out(ignored: Ignored) -> LeftOut {
    LeftOut {
        ignored,
        because: String::new(),
    }
}

/// A condition of the build that leaves out this much.
pub(super) fn when(ignored: Ignored) -> Condition {
    match ignored {
        Ignored::Never => Condition::ALWAYS,
        Ignored::Sometimes => Condition::named("unix"),
        Ignored::Always => Condition::Is(false),
    }
}

fn source(file: &str, parts: &[(&[&str], Ignored)]) -> Source {
    let part = |(places, ignored): &(&[&str], Ignored)| Part {
        places: places.iter().map(|&place| place.to_owned()).collect(),
        places_from_root: places.iter().map(|&place| place.to_owned()).collect(),
        is_like_a_root: false,
        when: when(*ignored),
        because: String::new(),
    };
    Source {
        file: file.to_owned(),
        functions: Vec::new(),
        parts: parts.iter().map(part).collect(),
    }
}

fn by_file(files: &[(&str, Ignored)]) -> ByFile {
    let files = files.iter();
    files
        .map(|(file, ignored)| ((*file).to_owned(), left_out(*ignored)))
        .collect()
}

#[test]
fn what_a_file_takes_in_is_taken_in_as_well_as_the_file_itself() {
    use Ignored::{Always, Never, Sometimes};
    let sources = [
        source("lib", &[(&["none", "a"], Never), (&["b"], Sometimes)]),
        source("a", &[(&["b"], Never), (&["gone"], Never)]),
        source("b", &[]),
        source("alone", &[(&["b"], Always)]),
    ];
    let right = by_file(&[("lib", Never), ("a", Never), ("b", Never)]);
    assert_eq!(taken_in(&sources, &by_file(&[("lib", Never)])), right);
    // A run begins at the first of them.
    let uses = |files: &[(&str, Ignored)]| -> ByUse {
        let files = by_file(files).into_iter();
        let both = files.flat_map(|(file, left_out)| {
            let as_from_root = file == "lib" || file == "alone";
            [For::ItsFunctions, For::ItsParts { as_from_root }]
                .map(|what| ((file.clone(), what), left_out.clone()))
        });
        both.collect()
    };
    let is_right = |files| is_complete(&uses(files), &sources);
    assert!(is_right(&[("lib", Never), ("a", Never), ("b", Never)]));
    for wrong in [
        &[("lib", Never)][..],
        &[("lib", Never), ("a", Never)],
        &[("lib", Never), ("a", Never), ("b", Sometimes)],
        &[("lib", Never), ("a", Sometimes), ("b", Never)],
    ] {
        assert!(!is_right(wrong), "{wrong:?}");
    }
    // Neither a condition of the file nor one of the part is a fault of the result.
    assert!(is_right(&[
        ("lib", Sometimes),
        ("a", Sometimes),
        ("b", Sometimes)
    ]));
    assert!(is_right(&[("alone", Never), ("b", Always)]));
}

#[test]
fn a_file_that_a_run_begins_at_takes_in_others_from_elsewhere() {
    use Ignored::Never;
    let taker = Source {
        parts: vec![Part {
            places: vec!["below".to_owned()],
            places_from_root: vec!["beside".to_owned()],
            is_like_a_root: false,
            when: Condition::ALWAYS,
            because: String::new(),
        }],
        ..source("taker", &[])
    };
    let mut by_path = source("by path", &[(&["taker"], Never)]);
    by_path.parts[0].is_like_a_root = true;
    let sources = [
        taker,
        source("by name", &[(&["taker"], Never)]),
        by_path,
        source("below", &[]),
        source("beside", &[]),
    ];
    let from = |root| taken_in(&sources, &by_file(&[(root, Never)]));
    for (root, others) in [
        ("taker", &["beside"][..]),
        ("by name", &["taker", "below"]),
        ("by path", &["taker", "beside"]),
    ] {
        let all = [&[root], others].concat();
        let all: Vec<_> = all.into_iter().map(|file| (file, Never)).collect();
        assert_eq!(from(root), by_file(&all), "{root}");
    }
}

#[test]
fn a_file_taken_in_under_each_of_two_conditions_is_always_there() {
    let [unix, other] = [
        Condition::named("unix"),
        Condition::named("unix").opposite(),
    ];
    let mut lib = source("lib", &[(&["a"], Ignored::Never), (&["a"], Ignored::Never)]);
    lib.parts[0].when = unix.clone();
    let sources = |second: Condition| {
        let mut lib = lib.clone();
        lib.parts[1].when = second;
        [lib, source("a", &[])]
    };
    let roots = by_file(&[("lib", Ignored::Never)]);
    let found = |second| taken_in(&sources(second), &roots)["a"].ignored;
    assert_eq!(found(other), Ignored::Never);
    assert_eq!(found(unix), Ignored::Sometimes);
}

#[test]
fn what_a_file_takes_in_depends_on_how_it_is_taken_in_itself() {
    use Ignored::{Never, Sometimes};
    let [unix, other] = [
        Condition::named("unix"),
        Condition::named("unix").opposite(),
    ];
    let mut lib = source("lib", &[(&["a"], Ignored::Never), (&["a"], Ignored::Never)]);
    lib.parts[0].when = unix;
    lib.parts[0].is_like_a_root = true;
    lib.parts[1].when = other;
    let mut a = source("a", &[(&["below"], Ignored::Never)]);
    a.parts[0].places_from_root = vec!["beside".to_owned()];
    let sources = [lib, a, source("below", &[]), source("beside", &[])];
    let found = taken_in(&sources, &by_file(&[("lib", Ignored::Never)]));
    for (file, ignored) in [("a", Never), ("below", Sometimes), ("beside", Sometimes)] {
        assert_eq!(found[file].ignored, ignored, "{file}");
    }
}
