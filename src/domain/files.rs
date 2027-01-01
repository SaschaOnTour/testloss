//! What snapshots and test data lost.

use std::borrow::Cow;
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
    part: fn(&[u8]) -> Cow<'_, [u8]>,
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
    part: snapshot_part,
    changed: other_content,
};

const DATA: Rules = Rules {
    deleted: Kind::DataDeleted,
    part: |content| Cow::Borrowed(content),
    changed: lost_lines,
};

/// Whether the body of each old snapshot still stands in one of the new ones.
pub(super) fn all_bodies_stand(before: &[&File], after: &[&File]) -> bool {
    let bodies = |files: &[&File]| -> BTreeSet<Vec<u8>> {
        let bodies = files.iter().map(|file| snapshot_part(&file.content));
        bodies.map(Cow::into_owned).collect()
    };
    bodies(before).is_subset(&bodies(after))
}

/// Whether each line of the old texts still stands in one of the new ones.
pub(super) fn all_lines_stand(before: &[&File], after: &[&File]) -> bool {
    let lines = |files: &[&File]| -> BTreeSet<Vec<u8>> {
        let texts = files.iter().filter_map(|file| text(&file.content));
        let lines = texts.flat_map(|text| {
            let lines = text.split(|byte| *byte == b'\n');
            let lines = lines.map(|line| line.strip_suffix(b"\r").unwrap_or(line).to_vec());
            lines.collect::<Vec<_>>()
        });
        lines.filter(|line| !line.is_empty()).collect()
    };
    lines(before).is_subset(&lines(after))
}

/// The snapshots that are gone or say something else.
#[ensures(!ret.is_empty() || all_bodies_stand(before, after))]
pub(crate) fn snapshots(before: &[&File], after: &[&File]) -> Vec<Finding> {
    losses(before, after, &SNAPSHOTS)
}

/// The test data that is gone, and the text files that lost lines.
#[ensures(!ret.is_empty() || all_lines_stand(before, after))]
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
        (rules.changed)(&(rules.part)(&old.content), &(rules.part)(&file.content))?;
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
        role: None,
        name: None,
        count: None,
        new_helpers: Vec::new(),
        perhaps_now: None,
        contract: None,
        because: None,
    }
}

/// The line above and the line below the header of a snapshot.
const RULE: &[u8] = b"---\n";
const END: &[u8] = b"\n---\n";

/// What insta writes into a header, the names of its older versions included.
const KEYS: [&[u8]; 10] = [
    b"source:",
    b"assertion_line:",
    b"description:",
    b"expression:",
    b"info:",
    b"input_file:",
    b"snapshot_kind:",
    b"extension:",
    b"created:",
    b"creator:",
];

/// Whether `cut` may be cut off a snapshot: nothing, or a header from its first line to its last.
pub(super) fn is_header(cut: &[u8]) -> bool {
    let within = cut.strip_prefix(RULE);
    let within = within.and_then(|rest| rest.strip_suffix(END));
    cut.is_empty() || within.is_some_and(is_from_insta)
}

/// Whether each entry between the two lines has a name that insta gives. A line that is set in
/// belongs to the entry above it.
fn is_from_insta(within: &[u8]) -> bool {
    let is_known = |line: &[u8]| {
        let mut values = KEYS.iter().filter_map(|key| line.strip_prefix(*key));
        // Only a blank or the end of the line makes it the name of an entry.
        values.any(|value| matches!(value, [] | [b' ', ..]))
    };
    let mut lines = within.split(|byte| *byte == b'\n');
    let is_part = |line: &[u8]| matches!(line, [] | [b' ' | b'-', ..]);
    lines.next().is_some_and(is_known) && lines.all(|line| is_part(line) || is_known(line))
}

/// What a snapshot says: its body, in which Windows may have ended the lines in its own way. `insta`
/// takes no notice of that either.
#[ensures(is_binary(content) || content.windows(3).any(|signs| signs == b"\r\r\n") || !ret.windows(2).any(|signs| signs == b"\r\n"))]
#[ensures(content.contains(&b'\r') && !is_binary(content) || *ret == *snapshot_body(content))]
fn snapshot_part(content: &[u8]) -> Cow<'_, [u8]> {
    if is_binary(content) {
        return Cow::Borrowed(snapshot_body(content));
    }
    let lines: Vec<_> = content
        .split(|byte| *byte == b'\n')
        .map(without_return)
        .collect();
    Cow::Owned(snapshot_body(&lines.join(&b'\n')).to_vec())
}

fn without_return(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r").unwrap_or(line)
}

/// What a text in UTF-8 can begin with. It is no part of the text.
const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";

/// Whether the two bytes stand at the beginning that say so, in one order or the other.
fn is_utf16(content: &[u8]) -> bool {
    matches!(content, [0xff, 0xfe, ..] | [0xfe, 0xff, ..])
}

/// A zero byte says that a file is no text. That is how `git` tells the two apart.
#[ensures(ret == (content.split(|byte| *byte == 0).count() > 1))]
fn is_binary(content: &[u8]) -> bool {
    content.contains(&0)
}

/// The text in the file as UTF-8, without the mark at its beginning that names another encoding. Only with
/// that mark a text can hold zero bytes.
#[ensures(ret.is_none() == (is_binary(content) && !is_utf16(content)))]
#[ensures(is_utf16(content) -> ret.as_ref().is_some_and(|text| text.len() <= 3 * (content.len() / 2 - 1)))]
#[ensures(content.strip_prefix(UTF8_MARK).is_some_and(|rest| !is_binary(rest)) -> ret.as_deref() == content.strip_prefix(UTF8_MARK))]
#[ensures(ret.as_ref().is_some_and(|text| is_binary(text)) -> is_binary(content))]
pub(super) fn text(content: &[u8]) -> Option<Cow<'_, [u8]>> {
    let units = |order: fn([u8; 2]) -> u16, rest: &[u8]| {
        let (units, _) = rest.as_chunks();
        let units: Vec<_> = units.iter().map(|unit| order(*unit)).collect();
        Cow::Owned(String::from_utf16_lossy(&units).into_bytes())
    };
    match content {
        [0xff, 0xfe, rest @ ..] => Some(units(u16::from_le_bytes, rest)),
        [0xfe, 0xff, rest @ ..] => Some(units(u16::from_be_bytes, rest)),
        [0xef, 0xbb, 0xbf, rest @ ..] if !is_binary(rest) => Some(Cow::Borrowed(rest)),
        _ => (!is_binary(content)).then_some(Cow::Borrowed(content)),
    }
}

/// The snapshot without the header insta writes, which names the test's file and line.
#[ensures(content.strip_suffix(ret).is_some_and(is_header))]
pub(super) fn snapshot_body(content: &[u8]) -> &[u8] {
    let parts = split_header(content).filter(|(header, _)| is_from_insta(header));
    parts.map_or(content, |(_, body)| body)
}

/// What stands between a first line of `---` and the next one, and what follows that.
#[ensures(ret.is_none_or(|(header, body)| header.len() + body.len() + RULE.len() + END.len() == content.len()))]
#[ensures(ret.is_none_or(|(_, body)| content.starts_with(RULE) && content.ends_with(body)))]
pub(super) fn split_header(content: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = content.strip_prefix(RULE)?;
    let end = position(rest, END)?;
    Some((&rest[..end], &rest[end + END.len()..]))
}

#[ensures(ret.is_none_or(|at| content[at..].starts_with(wanted)))]
#[ensures(ret.is_none() -> !(0..content.len()).any(|at| content[at..].starts_with(wanted)))]
fn position(content: &[u8], wanted: &[u8]) -> Option<usize> {
    content.windows(wanted.len()).position(|w| w == wanted)
}

fn other_content(before: &[u8], after: &[u8]) -> Option<Change> {
    (before != after).then_some(Change {
        kind: Kind::SnapshotChanged,
        count: None,
    })
}

/// The lines of a file that no longer stand in it. One that moved within it is still there, and a new
/// line makes up for none that is gone. A binary file has no lines.
fn lost_lines(before: &[u8], after: &[u8]) -> Option<Change> {
    let (before, after) = (text(before)?, text(after));
    let old_lines: Multiset<_> = lines(&before).collect();
    let new_lines = after.iter().flat_map(|after| lines(after)).collect();
    let count = Count {
        unit: Unit::Lines,
        before: old_lines.len(),
        after: old_lines.shared(&new_lines),
    };
    count.fell().then_some(Change {
        kind: Kind::DataShortened,
        count: Some(count),
    })
}

fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let whole = text.strip_suffix(b"\n").unwrap_or(text);
    let lines = whole.split(|byte| *byte == b'\n').map(without_return);
    lines.filter(move |_| !text.is_empty())
}
