//! From the bytes of a file to its syntax tree. Strings, comments and here-documents are no
//! commands there (INV-7).

use std::io::Cursor;
use std::ops::Range;

use brush_parser::ast::Program;
use brush_parser::{ParseError, Parser, ParserOptions, SourcePosition, Token, tokenize_str};

use super::nesting::{DEEPEST, with_ended_cases};
use super::substitutions::substitutions;
use crate::domain::files::File;
use crate::ports::source_reader::Unreadable;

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
    let source = with_ended_cases(source).map_err(|place| at(file, place, TOO_DEEP))?;
    let program =
        parsed(&source).map_err(|error| at(file, place_of(&error, &source), &cause_of(&error)))?;
    let tokens = tokenize_str(&source).unwrap_or_default();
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
            let cause = wrong_commands(&commands, depth)?;
            Some((line_and_column(&token.location().start), cause))
        })
}

/// Why these commands are no shell. Two forms are right that the parser cannot read, so it is given
/// them written in another way, and what was left out of them by itself.
fn wrong_commands(commands: &str, depth: usize) -> Option<String> {
    let commands = with_ended_cases(commands).ok().filter(|_| depth < DEEPEST);
    let Some(commands) = commands else {
        return Some(TOO_DEEP.to_owned());
    };
    let (plain, processes) = without_processes(&commands);
    let mut processes = processes.iter();
    wrong_as_read(&readable(plain), depth + 1)
        .or_else(|| processes.find_map(|one| wrong_commands(one, depth + 1)))
}

/// The same for commands that the parser can read if they are right.
fn wrong_as_read(commands: &str, depth: usize) -> Option<String> {
    match parsed(commands) {
        // Only what was cut off is missing.
        Err(ParseError::ParsingAtEndOfInput) if commands.ends_with(CUT_OFF) => None,
        Err(error) => Some(cause_of(&error)),
        Ok(_) => {
            let tokens = tokenize_str(commands).unwrap_or_default();
            wrong_substitution(&tokens, depth).map(|(_, cause)| cause)
        }
    }
}

fn parsed(source: &str) -> Result<Program, ParseError> {
    let source = Cursor::new(source.as_bytes());
    Parser::new(source, &ParserOptions::default()).parse_program()
}

/// What is missing where the parser took the `)` of a pattern for the end of the `$(…)`.
const CUT_OFF: &str = ") :;; esac";

/// The commands as the parser can read them: a `case` that ends with its first pattern is completed.
fn readable(plain: String) -> String {
    let completed = format!("{plain}{CUT_OFF}");
    let is_cut_off = match parsed(&completed) {
        Ok(_) => true,
        Err(error) => matches!(error, ParseError::ParsingAtEndOfInput),
    };
    if is_cut_off { completed } else { plain }
}

/// The commands without the value of each `x=<(…)` or `x=>(…)`, and the commands in these values.
fn without_processes(commands: &str) -> (String, Vec<&str>) {
    let tokens = tokenize_str(commands).unwrap_or_default();
    let (mut plain, mut processes) = (String::new(), Vec::new());
    let mut written = 0;
    let mut rest = &tokens[..];
    while let [_, others @ ..] = rest {
        rest = if let Some(process) = Process::assigned_by(rest) {
            plain.push_str(&commands[written..process.start]);
            written = process.end;
            processes.push(&commands[process.within]);
            process.behind
        } else {
            others
        };
    }
    (plain + &commands[written..], processes)
}

/// A `<(…)`, from where to where it goes, and what follows it.
struct Process<'t> {
    start: usize,
    end: usize,
    /// Where the commands in it stand.
    within: Range<usize>,
    behind: &'t [Token],
}

impl<'t> Process<'t> {
    /// That of an `x=<(…)` or `x=>(…)`, if the tokens begin with one.
    fn assigned_by(tokens: &'t [Token]) -> Option<Self> {
        let [Token::Word(name, _), less, open, within @ ..] = tokens else {
            return None;
        };
        let is_form = is_operator(less, "<") || is_operator(less, ">");
        let is_one = less.location().end.byte_offset == open.location().start.byte_offset;
        if !name.ends_with('=') || !is_form || !is_operator(open, "(") || !is_one {
            return None;
        }
        let mut within = within.iter();
        let mut depth = 1_usize;
        let end = within.find(|token| {
            depth += usize::from(is_operator(token, "("));
            depth -= usize::from(is_operator(token, ")"));
            depth == 0
        })?;
        Some(Self {
            start: less.location().start.byte_offset,
            end: end.location().end.byte_offset,
            within: open.location().end.byte_offset..end.location().start.byte_offset,
            behind: within.as_slice(),
        })
    }
}

pub(super) fn is_operator(token: &Token, wanted: &str) -> bool {
    matches!(token, Token::Operator(operator, _) if operator == wanted)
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

pub(super) fn line_and_column(place: &SourcePosition) -> (usize, usize) {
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
