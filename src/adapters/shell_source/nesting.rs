//! How deep a script stands in parentheses and `case`, and where the parser would not see that a `case` ends.

use std::ops::Range;

use brush_parser::{Token, tokenize_str};

use super::parse::{is_operator, line_and_column};

/// How deep parentheses and `case` may stand in each other. When one of them is never closed, the
/// parser takes twice as long for each further level, so at 40 of them it would not end.
pub(super) const DEEPEST: usize = 16;

/// How many of them may be a `case`. The parser reads a branch twice if no `;;` ends it, and with it all that
/// stands in it, however long that is. So this is no more than twice as deep as real scripts go.
const DEEPEST_CASE: usize = 6;

/// The words behind which a command begins as it does before them. `-p` belongs to `time`.
const BEFORE_A_COMMAND: [&str; 14] = [
    "!", "{", "}", "if", "then", "elif", "else", "fi", "while", "until", "do", "done", "time", "-p",
];

/// The words behind which a name stands, whatever it is, before a command begins.
const BEFORE_A_NAME: [&str; 2] = ["for", "function"];

/// What has to be closed again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Parenthesis,
    Case,
    /// `x=(…)`, which holds words only.
    Array,
    /// `[[ … ]]`, which holds no commands either.
    Test,
}

/// What can stand next. Only where a command begins `case` and `esac` are more than words.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Command,
    Name,
    /// Behind a `coproc`.
    NameOrCommand,
    Argument,
    /// What an `x=` is given.
    Value,
    /// The word behind a `case`.
    Subject,
    /// The `in` behind that.
    In,
    /// The patterns of a branch, or the `esac`. Behind a first branch the `;;` stands that ended the last one.
    Branch(Option<BranchEnd>),
    Pattern,
}

/// Where a `;;` stands, and what says the same before an `esac`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct BranchEnd {
    start: usize,
    end: usize,
    without: &'static str,
}

/// The way through the tokens of a script.
struct Walk {
    open: Vec<Open>,
    place: Place,
}

/// The script without the last `;;` of a `case` before a `)`, which says the same. The parser takes the `esac )`
/// behind it for one more pattern, and the `case` for one that never ends. All else stays where it is. An error
/// is where more than [`DEEPEST`] are open, or more than [`DEEPEST_CASE`] are a `case`, which is one from its `in` on.
pub(super) fn with_ended_cases(source: &str) -> Result<String, (usize, usize)> {
    // What cannot be split into tokens is refused by the parser, with its place.
    let tokens = tokenize_str(source).unwrap_or_default();
    let mut script = source.to_owned();
    let mut walk = Walk {
        open: Vec::new(),
        place: Place::Command,
    };
    for (index, token) in tokens.iter().enumerate() {
        let behind = tokens.get(index + 1);
        if let Place::Branch(Some(BranchEnd {
            start,
            end,
            without,
        })) = walk.place
            && is_word(token, "esac")
            && behind.is_some_and(|behind| is_operator(behind, ")"))
        {
            let width = end - start;
            script.replace_range(start..end, &format!("{without:width$}"));
        }
        walk.pass(token);
        if walk.is_too_deep() {
            return Err(line_and_column(&token.location().start));
        }
    }
    Ok(script)
}

impl Walk {
    fn pass(&mut self, token: &Token) {
        self.place = match (self.open.last(), token) {
            (Some(Open::Array), _) if is_operator(token, ")") => {
                self.close(Open::Array, Place::Argument)
            }
            (Some(Open::Test), _) if is_word(token, "]]") => self.close(Open::Test, Place::Command),
            (Some(Open::Array | Open::Test), _) => Place::Argument,
            (_, Token::Operator(sign, span)) => {
                self.behind_sign(sign, span.start.byte_offset..span.end.byte_offset)
            }
            (_, Token::Word(word, _)) => self.behind_word(word),
        };
    }

    fn behind_sign(&mut self, sign: &str, range: Range<usize>) -> Place {
        match (self.place, sign) {
            (Place::Subject | Place::In | Place::Branch(_), "\n") => self.place,
            (Place::Branch(_) | Place::Pattern, ")") => Place::Command,
            (Place::Branch(_) | Place::Pattern, _) => Place::Pattern,
            (Place::Value, "(") => self.enter(Open::Array, Place::Argument),
            (_, "(") => self.enter(Open::Parenthesis, Place::Command),
            (_, ")") => self.close(Open::Parenthesis, Place::Command),
            (_, ";;" | ";&" | ";;&") if self.open.last() == Some(&Open::Case) => {
                // Behind an argument an `esac` would be one more.
                let is_ended = self.place == Place::Command;
                Place::Branch(Some(BranchEnd {
                    start: range.start,
                    end: range.end,
                    without: if is_ended { "" } else { ";" },
                }))
            }
            (_, ";" | ";;" | "&" | "&&" | "|" | "||" | "|&" | "\n") => Place::Command,
            // The file of a redirection.
            _ => Place::Argument,
        }
    }

    fn behind_word(&mut self, word: &str) -> Place {
        match (self.place, word) {
            (Place::Subject, _) => Place::In,
            (Place::In, "in") => self.enter(Open::Case, Place::Branch(None)),
            (Place::Branch(_) | Place::Command, "esac") => self.close(Open::Case, Place::Command),
            (Place::Branch(_) | Place::Pattern, _) => Place::Pattern,
            (Place::Command | Place::NameOrCommand, "case") => Place::Subject,
            (Place::Command, "[[") => self.enter(Open::Test, Place::Argument),
            (Place::Command, "coproc") => Place::NameOrCommand,
            (Place::Command, _) if BEFORE_A_NAME.contains(&word) => Place::Name,
            (Place::Command, _) if BEFORE_A_COMMAND.contains(&word) => Place::Command,
            (Place::Name | Place::NameOrCommand, _) => Place::Command,
            _ if word.ends_with('=') => Place::Value,
            _ => Place::Argument,
        }
    }

    fn enter(&mut self, what: Open, within: Place) -> Place {
        self.open.push(what);
        within
    }

    /// Closes nothing if something else was opened last.
    fn close(&mut self, what: Open, behind: Place) -> Place {
        self.open.pop_if(|last| *last == what);
        behind
    }

    fn is_too_deep(&self) -> bool {
        let cases = self.open.iter().filter(|one| **one == Open::Case).count();
        self.open.len() > DEEPEST || cases > DEEPEST_CASE
    }
}

fn is_word(token: &Token, wanted: &str) -> bool {
    matches!(token, Token::Word(word, _) if word == wanted)
}
