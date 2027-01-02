//! How deep a script stands in parentheses and `case`, and where the parser would not see that a `case` ends.

use brush_parser::{Token, tokenize_str};

use super::parse::{is_operator, line_and_column};

/// How deep parentheses and `case` may stand in each other. When one of them is never closed, the
/// parser takes twice as long for each further level, so at 40 of them it would not end.
pub(super) const DEEPEST: usize = 16;

/// How many of them may be a `case`. The parser reads a branch twice if no `;;` ends it, and with it all that
/// stands in it, however long that is. So this is no more than twice as deep as real scripts go.
const DEEPEST_CASE: usize = 6;

/// The words behind which a command can begin, or an `esac` can stand.
const BEFORE_A_COMMAND: [&str; 16] = [
    "!", "{", "}", "]]", "if", "then", "elif", "else", "fi", "while", "until", "do", "done",
    "esac", "in", "time",
];

/// What has to be closed again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Parenthesis,
    Case,
}

/// The script with a `;` behind each `esac` before a `)`, which says the same. The parser takes `esac )` for
/// one more pattern, and the `case` for one that never ends. An error is where too many are open.
pub(super) fn with_ended_cases(source: &str) -> Result<String, (usize, usize)> {
    // What cannot be split into tokens is refused by the parser, with its place.
    let tokens = tokenize_str(source).unwrap_or_default();
    let (mut script, mut written) = (String::new(), 0);
    for end in ends_before_a_parenthesis(&tokens)? {
        script = script + &source[written..end] + ";";
        written = end;
    }
    Ok(script + &source[written..])
}

/// Behind which bytes a `case` has ended and a `)` follows, or where more than [`DEEPEST`] are open, or more
/// than [`DEEPEST_CASE`] are a `case`.
fn ends_before_a_parenthesis(tokens: &[Token]) -> Result<Vec<usize>, (usize, usize)> {
    let (mut open, mut ends) = (Vec::new(), Vec::new());
    for (index, token) in tokens.iter().enumerate() {
        let behind = &tokens[index + 1..];
        match step(&tokens[..index], token, behind) {
            Some(Step::Opens(what)) => open.push(what),
            Some(Step::Closes(what)) => {
                let closed = open.pop_if(|last| *last == what);
                let is_before = behind.first().is_some_and(|next| is_operator(next, ")"));
                if closed == Some(Open::Case) && is_before {
                    ends.push(token.location().end.byte_offset);
                }
            }
            None => {}
        }
        let cases = open.iter().filter(|one| **one == Open::Case).count();
        if open.len() > DEEPEST || cases > DEEPEST_CASE {
            return Err(line_and_column(&token.location().start));
        }
    }
    Ok(ends)
}

/// What a token does to what is open. It closes nothing if something else was opened last, as a `)` behind the
/// pattern of a `case`.
enum Step {
    Opens(Open),
    Closes(Open),
}

fn step(before: &[Token], token: &Token, behind: &[Token]) -> Option<Step> {
    let word = match token {
        Token::Operator(sign, _) if sign == "(" => return Some(Step::Opens(Open::Parenthesis)),
        Token::Operator(sign, _) if sign == ")" => return Some(Step::Closes(Open::Parenthesis)),
        Token::Word(word, _) if before.last().is_none_or(can_end_before_a_command) => word,
        _ => return None,
    };
    match word.as_str() {
        "case" if has_branches(behind) => Some(Step::Opens(Open::Case)),
        "esac" => Some(Step::Closes(Open::Case)),
        _ => None,
    }
}

/// Whether an `in` follows the word behind a `case`. Else it is the pattern of another one.
fn has_branches(behind: &[Token]) -> bool {
    let behind = behind.iter().skip(1);
    let mut behind = behind.skip_while(|token| is_operator(token, "\n"));
    matches!(behind.next(), Some(Token::Word(word, _)) if word == "in")
}

/// Elsewhere `case` and `esac` are words like any other.
fn can_end_before_a_command(token: &Token) -> bool {
    match token {
        Token::Operator(..) => true,
        Token::Word(word, _) => BEFORE_A_COMMAND.contains(&word.as_str()),
    }
}
