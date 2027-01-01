//! The commands within `$(…)`. Their calls are not compared, but one that is no shell makes the whole
//! script none, as `bash -n` has it.

use brush_parser::word::{self, WordPiece, WordPieceWithSource};
use brush_parser::{ParserOptions, Token};

/// The commands in the words of a script, each with the token it stands in.
pub(super) fn substitutions(tokens: &[Token]) -> Vec<(&Token, String)> {
    let mut found = Vec::new();
    let mut rest = tokens;
    while let [token, behind @ ..] = rest {
        rest = behind_here_document(token, behind);
        let commands = within(token.to_str()).into_iter();
        found.extend(commands.map(|commands| (token, commands)));
    }
    found
}

/// What follows the token. Of a here-document that is what follows its tag, its text and the tag
/// again: `bash` looks into that text only when it gets there.
fn behind_here_document<'t>(token: &Token, behind: &'t [Token]) -> &'t [Token] {
    match (token.to_str(), behind) {
        ("<<" | "<<-", [_, _, _, behind @ ..]) => behind,
        _ => behind,
    }
}

/// The commands in the word that `bash` looks into before it runs the script.
fn within(word: &str) -> Vec<String> {
    let commands = commands_in(word).into_iter();
    let read = commands.filter(|(form, _)| *form == Form::Parentheses);
    read.map(|(_, commands)| commands).collect()
}

/// How commands within a word are written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// `$(…)`
    Parentheses,
    /// `` `…` ``, which `bash` reads only when it gets there.
    Backquotes,
}

/// The commands that run when the word is used, and so none in single quotes. A word that cannot be taken
/// apart is a matter for the running shell.
pub(super) fn commands_in(word: &str) -> Vec<(Form, String)> {
    let pieces = word::parse(word, &ParserOptions::default());
    in_pieces(word, &pieces.unwrap_or_default())
}

fn in_pieces(word: &str, pieces: &[WordPieceWithSource]) -> Vec<(Form, String)> {
    let in_piece = |piece: &WordPieceWithSource| match &piece.piece {
        WordPiece::CommandSubstitution(commands) => vec![(Form::Parentheses, commands.clone())],
        WordPiece::BackquotedCommandSubstitution(commands) => {
            vec![(Form::Backquotes, commands.clone())]
        }
        WordPiece::DoubleQuotedSequence(inner) | WordPiece::GettextDoubleQuotedSequence(inner) => {
            in_pieces(word, inner)
        }
        // Without its `$` a `${x:-…}` or `$((…))` is text, and what stands in it is found.
        WordPiece::ParameterExpansion(_) | WordPiece::ArithmeticExpression(_) => {
            let source = word.get(piece.start_index..piece.end_index);
            let inner = source.and_then(|source| source.strip_prefix('$'));
            commands_in(inner.unwrap_or_default())
        }
        _ => Vec::new(),
    };
    pieces.iter().flat_map(in_piece).collect()
}
