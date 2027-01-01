//! The patterns of `collect_ignore_glob`, as the `fnmatch` of Python reads them.

use std::iter::once;

/// What a part of a pattern stands for.
enum Part {
    /// `*`, a `/` included
    AnyText,
    /// `?`
    AnySign,
    Sign(char),
    /// `[a-c]` or `[!a-c]`, by the first and the last of each range.
    OneOf {
        ranges: Vec<(char, char)>,
        is_wanted: bool,
    },
}

/// Whether the pattern fits the file or a folder it is in.
pub(super) fn covers(pattern: &str, path: &str) -> bool {
    let parts = parts(&plain(pattern));
    let folders = path.match_indices('/').map(|(end, _)| &path[..end]);
    folders.chain(once(path)).any(|place| fits(&parts, place))
}

/// The path without what does not change where it leads: `./a//b/`
pub(super) fn plain(path: &str) -> String {
    let parts = path.split('/').filter(|part| !matches!(*part, "" | "."));
    parts.collect::<Vec<_>>().join("/")
}

fn parts(pattern: &str) -> Vec<Part> {
    let signs: Vec<_> = pattern.chars().collect();
    let mut rest = &signs[..];
    let mut parts = Vec::new();
    while let Some((first, behind)) = rest.split_first() {
        let set = (*first == '[').then_some(behind).and_then(one_of);
        let (part, behind) = set.unwrap_or_else(|| (single(*first), behind));
        parts.push(part);
        rest = behind;
    }
    parts
}

fn single(sign: char) -> Part {
    match sign {
        '*' => Part::AnyText,
        '?' => Part::AnySign,
        other => Part::Sign(other),
    }
}

/// The set that begins behind a `[`, and what follows it. One without an end is none. A `]` at its
/// beginning belongs to it.
fn one_of(signs: &[char]) -> Option<(Part, &[char])> {
    let inner = signs.strip_prefix(&['!']).unwrap_or(signs);
    let end = inner.iter().skip(1).position(|sign| *sign == ']')? + 1;
    let (set, behind) = inner.split_at(end);
    let part = Part::OneOf {
        ranges: ranges(set),
        is_wanted: inner.len() == signs.len(),
    };
    Some((part, &behind[1..]))
}

fn ranges(mut set: &[char]) -> Vec<(char, char)> {
    let mut ranges = Vec::new();
    while let [first, behind @ ..] = set {
        let (last, behind) = match behind {
            ['-', last, behind @ ..] => (last, behind),
            _ => (first, behind),
        };
        ranges.push((*first, *last));
        set = behind;
    }
    ranges
}

impl Part {
    fn is(&self, sign: char) -> bool {
        match self {
            Self::AnyText | Self::AnySign => true,
            Self::Sign(wanted) => *wanted == sign,
            Self::OneOf { ranges, is_wanted } => {
                let is_in = |(first, last): &(char, char)| (*first..=*last).contains(&sign);
                ranges.iter().any(is_in) == *is_wanted
            }
        }
    }
}

fn fits(parts: &[Part], path: &str) -> bool {
    let path: Vec<_> = path.chars().collect();
    // Of each beginning of the path, by its length, whether the pattern so far fits it.
    let mut fitting: Vec<_> = once(true).chain(path.iter().map(|_| false)).collect();
    for part in parts {
        if let Part::AnyText = part {
            let mut is_behind = false;
            for fits in &mut fitting {
                is_behind |= *fits;
                *fits = is_behind;
            }
        } else {
            let next = path.iter().zip(&fitting);
            let next = next.map(|(found, fits)| *fits && part.is(*found));
            fitting = once(false).chain(next).collect();
        }
    }
    fitting.last() == Some(&true)
}
