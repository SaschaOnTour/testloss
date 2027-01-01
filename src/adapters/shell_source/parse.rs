//! From the bytes of a file to its syntax tree. Strings, comments and here-documents are no
//! commands there (INV-7).

use std::io::Cursor;

use brush_parser::ast::Program;
use brush_parser::{ParseError, Parser, ParserOptions, SourcePosition, Token, tokenize_str};

use super::substitutions::substitutions;
use crate::domain::files::File;
use crate::ports::source_reader::Unreadable;

/// How deep parentheses and `case` may stand in each other. When one of them is never closed, the
/// parser takes twice as long for each further level, so at 40 of them it would not end.
const DEEPEST: usize = 16;

const TOO_DEEP: &str = "parentheses or `case` stand too deep in each other";

/// The parser knows no `select`, and takes the `)` of a pattern for the end of the `$(…)` around it.
const WRONG_SYNTAX: &str = "the shell syntax is wrong; or this is a `case` within `$(…)`, whose \
                            patterns can only be read when written as `(a)` instead of `a)`, or a \
                            `select`, which cannot be read at all";

/// The text of the file.
pub(super) fn text(file: &File) -> Result<&str, Unreadable> {
    std::str::from_utf8(&file.content).map_err(|e| {
        let readable = String::from_utf8_lossy(&file.content[..e.valid_up_to()]);
        at(&file.path, end_of(&readable), &e.to_string())
    })
}

/// The tree of the script, or where and why it is no shell.
pub(super) fn program(file: &str, source: &str) -> Result<Program, Unreadable> {
    // What cannot be split into tokens is refused below, with its place.
    let tokens = tokenize_str(source).unwrap_or_default();
    if let Some(place) = too_deep(&tokens) {
        return Err(at(file, place, TOO_DEEP));
    }
    let mut parser = Parser::new(Cursor::new(source.as_bytes()), &ParserOptions::default());
    let program = parser
        .parse_program()
        .map_err(|error| at(file, place_of(&error, source), &cause_of(&error)))?;
    match wrong_substitution(&tokens, 0) {
        Some((place, cause)) => Err(at(file, place, &cause)),
        None => Ok(program),
    }
}

/// Where the commands of a `$(…)` in one of these words are no shell, and why. A place within a word
/// is that of the word.
fn wrong_substitution(tokens: &[Token], depth: usize) -> Option<((usize, usize), String)> {
    substitutions(tokens)
        .into_iter()
        .find_map(|(token, commands)| {
            let cause = if depth == DEEPEST {
                Some(TOO_DEEP.to_owned())
            } else {
                wrong_commands(&commands, depth)
            };
            Some((line_and_column(&token.location().start), cause?))
        })
}

/// Why these commands are no shell. Nothing is said where the parser may be the one that is wrong.
fn wrong_commands(commands: &str, depth: usize) -> Option<String> {
    let tokens = tokenize_str(commands).unwrap_or_default();
    let mut parser = Parser::new(Cursor::new(commands.as_bytes()), &ParserOptions::default());
    match parser.parse_program() {
        Err(error) => (!is_beyond_the_parser(&tokens)).then(|| cause_of(&error)),
        Ok(_) => wrong_substitution(&tokens, depth + 1).map(|(_, cause)| cause),
    }
}

/// Whether one of two forms stands there that are right and that the parser cannot read: a `case`,
/// whose `a)` it takes for the end of the `$(…)`, and `x=<(…)`.
fn is_beyond_the_parser(tokens: &[Token]) -> bool {
    let is_assigned = |two: &[Token]| match two {
        [Token::Word(name, _), Token::Operator(sign, _)] => name.ends_with('=') && sign == "<",
        _ => false,
    };
    let has_case = tokens.iter().any(|token| is_word(Some(token), "case"));
    has_case || tokens.windows(2).any(is_assigned)
}

/// What has to be closed again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Parenthesis,
    Case,
}

/// Where more than [`DEEPEST`] of them are open, if anywhere.
fn too_deep(tokens: &[Token]) -> Option<(usize, usize)> {
    let mut open = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Operator(operator, _) if operator == "(" => open.push(Open::Parenthesis),
            // One behind the pattern of a `case` closes nothing.
            Token::Operator(operator, _) if operator == ")" => close(&mut open, Open::Parenthesis),
            Token::Word(word, _) if word == "case" && is_word(tokens.get(index + 2), "in") => {
                open.push(Open::Case);
            }
            Token::Word(word, _) if word == "esac" => close(&mut open, Open::Case),
            _ => {}
        }
        if open.len() > DEEPEST {
            return Some(line_and_column(&token.location().start));
        }
    }
    None
}

fn close(open: &mut Vec<Open>, what: Open) {
    if open.last() == Some(&what) {
        open.pop();
    }
}

fn is_word(token: Option<&Token>, wanted: &str) -> bool {
    matches!(token, Some(Token::Word(word, _)) if word == wanted)
}

fn cause_of(error: &ParseError) -> String {
    match error {
        ParseError::Tokenizing { inner, .. } => inner.to_string(),
        _ => WRONG_SYNTAX.to_owned(),
    }
}

fn place_of(error: &ParseError, source: &str) -> (usize, usize) {
    match error {
        ParseError::ParsingNear(place)
        | ParseError::Tokenizing {
            position: Some(place),
            ..
        } => line_and_column(place),
        _ => end_of(source),
    }
}

fn line_and_column(place: &SourcePosition) -> (usize, usize) {
    (place.line, place.column)
}

/// The place behind the last character.
fn end_of(text: &str) -> (usize, usize) {
    let last = text.rsplit('\n').next().unwrap_or(text);
    (text.matches('\n').count() + 1, last.chars().count() + 1)
}

fn at(file: &str, (line, column): (usize, usize), cause: &str) -> Unreadable {
    Unreadable {
        file: file.to_owned(),
        line,
        column,
        cause: cause.to_owned(),
    }
}
