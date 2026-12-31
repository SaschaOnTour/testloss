//! What snapshots and test data lost.

use std::collections::{BTreeMap, BTreeSet};

use contracts::ensures;

use super::finding::{Count, Finding, Kind, Revision, Unit, all_fell};
use super::multiset::Multiset;

/// A file of one tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) path: String,
    pub(crate) content: Vec<u8>,
}

/// What a kind of file counts as a loss.
struct Rules {
    deleted: Kind,
    /// The part of a file that matters, so what stands around it may change.
    part: fn(&[u8]) -> &[u8],
    /// The loss of a file that is still there, if any, with its kind.
    changed: fn(&[u8], &[u8]) -> Option<Change>,
}

/// What happened to a file that is still there.
struct Change {
    kind: Kind,
    count: Option<Count>,
}

const SNAPSHOTS: Rules = Rules {
    deleted: Kind::SnapshotDeleted,
    part: snapshot_body,
    changed: other_content,
};

const DATA: Rules = Rules {
    deleted: Kind::DataDeleted,
    part: |content| content,
    changed: lost_lines,
};

/// Whether the body of each old snapshot still stands in one of the new ones.
pub(super) fn all_bodies_stand(before: &[&File], after: &[&File]) -> bool {
    let bodies = |files: &[&File]| -> BTreeSet<Vec<u8>> {
        let bodies = files.iter().map(|file| snapshot_body(&file.content));
        bodies.map(<[u8]>::to_vec).collect()
    };
    bodies(before).is_subset(&bodies(after))
}

/// The snapshots that are gone or say something else.
#[ensures(!ret.is_empty() || all_bodies_stand(before, after))]
pub(crate) fn snapshots(before: &[&File], after: &[&File]) -> Vec<Finding> {
    losses(before, after, &SNAPSHOTS)
}

/// The test data that is gone, and the text files that lost lines.
pub(crate) fn data(before: &[&File], after: &[&File]) -> Vec<Finding> {
    losses(before, after, &DATA)
}

#[ensures(ret.len() <= before.len())]
#[ensures(all_fell(&ret))]
#[ensures(!after.is_empty() || ret.len() == before.len())]
fn losses(before: &[&File], after: &[&File], rules: &Rules) -> Vec<Finding> {
    let (old, mut new) = (by_path(before), by_path(after));
    let mut still_there = Vec::new();
    let mut gone = Vec::new();
    for (path, file) in old {
        match new.remove(path) {
            Some(now) => still_there.push((file, now)),
            None => gone.push(file),
        }
    }
    let mut new: Vec<_> = new.into_values().collect();
    let changed = still_there
        .into_iter()
        .filter_map(|(old, now)| changed(old, now, rules));
    let deleted = gone
        .into_iter()
        .filter_map(|old| deleted(old, &mut new, rules));
    changed.chain(deleted).collect()
}

fn by_path<'a>(files: &[&'a File]) -> BTreeMap<&'a str, &'a File> {
    files
        .iter()
        .map(|file| (file.path.as_str(), *file))
        .collect()
}

fn changed(old: &File, file: &File, rules: &Rules) -> Option<Finding> {
    let Change { kind, count } =
        (rules.changed)((rules.part)(&old.content), (rules.part)(&file.content))?;
    Some(Finding {
        count,
        ..on(old, kind, Revision::New)
    })
}

/// A file whose content stands in a new one has only moved.
fn deleted(old: &File, new: &mut Vec<&File>, rules: &Rules) -> Option<Finding> {
    let same = |file: &&File| (rules.part)(&file.content) == (rules.part)(&old.content);
    let moved = new.iter().position(same).map(|index| new.remove(index));
    moved
        .is_none()
        .then(|| on(old, rules.deleted, Revision::Old))
}

fn on(file: &File, kind: Kind, revision: Revision) -> Finding {
    Finding {
        file: file.path.clone(),
        line: None,
        kind,
        revision,
        language: None,
        name: None,
        count: None,
        new_helpers: Vec::new(),
        perhaps_now: None,
        because: None,
    }
}

/// The line above and the line below the header of a snapshot.
const RULE: &[u8] = b"---\n";
const END: &[u8] = b"\n---\n";

/// Whether `cut` may be cut off a snapshot: nothing, or a header from its first line to its last.
pub(super) fn is_header(cut: &[u8]) -> bool {
    cut.is_empty() || cut.starts_with(RULE) && cut.ends_with(END)
}

/// The snapshot without the header insta writes, which names the test's file and line.
#[ensures(content.strip_suffix(ret).is_some_and(is_header))]
pub(super) fn snapshot_body(content: &[u8]) -> &[u8] {
    let header = content.strip_prefix(RULE);
    let end = header.and_then(|rest| position(rest, END));
    match (header, end) {
        (Some(rest), Some(end)) => &rest[end + END.len()..],
        _ => content,
    }
}

fn position(content: &[u8], wanted: &[u8]) -> Option<usize> {
    content.windows(wanted.len()).position(|w| w == wanted)
}

fn other_content(before: &[u8], after: &[u8]) -> Option<Change> {
    (before != after).then_some(Change {
        kind: Kind::SnapshotChanged,
        count: None,
    })
}

/// The lines of a text file that no longer stand in it. One that moved within it is still there,
/// and a new line makes up for none that is gone.
fn lost_lines(before: &[u8], after: &[u8]) -> Option<Change> {
    let old = std::str::from_utf8(before).ok()?;
    let new = String::from_utf8_lossy(after);
    let old_lines: Multiset = old.lines().collect();
    let count = Count {
        unit: Unit::Lines,
        before: old_lines.len(),
        after: old_lines.shared(&new.lines().collect()),
    };
    count.fell().then_some(Change {
        kind: Kind::DataShortened,
        count: Some(count),
    })
}
