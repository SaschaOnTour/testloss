//! Which functions of a script a piece of it may mean.

use std::collections::BTreeSet;

/// How `bash` lists the functions there are. With a name behind it, all but the last one only look that
/// one up.
const LISTS: [&str; 5] = [
    "declare -F",
    "declare -f",
    "typeset -F",
    "typeset -f",
    "compgen",
];

/// What gives a number or a word that no function has in its name.
const NUMBERS: [&str; 8] = [
    "$$",
    "$RANDOM",
    "${RANDOM",
    "$BASHPID",
    "$EPOCH",
    "$(date",
    "$(mktemp",
    "$(uuidgen",
];

/// What a piece of a script says.
pub(super) struct Said {
    names: BTreeSet<String>,
    /// How names begin of which the rest is open: `test_$i`, `test_{1..3}` or `^test_[a-z]*`
    beginnings: BTreeSet<String>,
    /// How names end whose beginning is open: `${i}_test`
    endings: BTreeSet<String>,
    lists_all: bool,
}

/// A part of a text that can be a name or belong to one, and what stands around it.
struct Fragment<'t> {
    before: &'t str,
    name: &'t str,
    behind: &'t str,
}

impl Said {
    pub(super) fn by(text: &str) -> Self {
        let fragments = fragments(text);
        let plain = fragments.iter().map(|one| one.name);
        let open = fragments
            .iter()
            .filter(|one| !is_path(one.before) && !is_file(one.behind));
        let beginnings = open
            .clone()
            .filter(|one| is_beginning(one.name, one.behind));
        let endings = open.filter(|one| one.before.ends_with('}'));
        Self {
            names: plain.chain(with_signs(text)).map(str::to_owned).collect(),
            beginnings: beginnings.map(|one| one.name.to_owned()).collect(),
            endings: endings.map(|one| one.name.to_owned()).collect(),
            lists_all: lists(text),
        }
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    /// Whether the function may be among those that the script looks for here.
    pub(super) fn may_find(&self, name: &str) -> bool {
        self.lists_all
            || self.beginnings.iter().any(|one| name.starts_with(one))
            || self.endings.iter().any(|one| name.ends_with(one))
    }
}

/// Whether what follows it is a part of a path: `/tmp/test_$i` names a file.
fn is_path(before: &str) -> bool {
    let folder = before.strip_suffix('/');
    folder.is_some_and(|folder| folder.ends_with(|sign| is_part(sign) || ".~)}".contains(sign)))
}

/// Whether the word goes on to the ending of a file: `test_*.log`
fn is_file(behind: &str) -> bool {
    let end = behind.find(|sign: char| sign.is_whitespace() || ";|&<>".contains(sign));
    // The two dots of `{1..3}` are none of these.
    let word = behind[..end.unwrap_or(behind.len())].replace("..", "");
    // No letter comes right behind a name, so the first of these is none.
    let mut pieces = word.split('.');
    pieces.any(|piece| piece.starts_with(char::is_alphabetic))
}

/// Whether a name only begins here. One with a `_` at its end is none yet, and a pattern or a variable
/// behind it says how it goes on.
fn is_beginning(name: &str, behind: &str) -> bool {
    let behind = behind.trim_start_matches(is_quote);
    let is_open = behind.starts_with(|sign| "$`{[*?%\\".contains(sign));
    let is_numbered = NUMBERS.iter().any(|number| behind.starts_with(number));
    (is_open || name.ends_with('_')) && !is_numbered
}

fn is_part(sign: char) -> bool {
    sign.is_alphanumeric() || sign == '_'
}

fn fragments(text: &str) -> Vec<Fragment<'_>> {
    let mut start = 0;
    let of_piece = |piece: &str| {
        let name = piece.trim_end_matches(|sign| !is_part(sign));
        let (before, rest) = text.split_at(start);
        let (name, behind) = rest.split_at(name.len());
        start += piece.len();
        Fragment {
            before,
            name,
            behind,
        }
    };
    let pieces = text.split_inclusive(|sign| !is_part(sign));
    let fragments = pieces.map(of_piece);
    fragments.filter(|one| !one.name.is_empty()).collect()
}

/// The names with a sign in them, such as `say-hello` and `log::info`.
fn with_signs(text: &str) -> impl Iterator<Item = &str> {
    const SIGNS: [char; 3] = ['-', '.', ':'];
    let names = text.split(|sign| !is_part(sign) && !SIGNS.contains(&sign));
    names.map(|name| name.trim_matches(SIGNS))
}

fn lists(text: &str) -> bool {
    let is_list = |list: &str| {
        let mut behind = text.split(list).skip(1);
        behind.any(|behind| list == "compgen" || !looks_one_up(behind))
    };
    LISTS.into_iter().any(is_list)
}

fn looks_one_up(behind: &str) -> bool {
    let name = behind.trim_start().trim_start_matches(is_quote);
    name.starts_with(|sign| is_part(sign) || sign == '$')
}

fn is_quote(sign: char) -> bool {
    sign == '"' || sign == '\''
}
