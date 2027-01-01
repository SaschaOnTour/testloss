//! From the bytes of a file to its syntax tree. Strings and comments are no code there (INV-7).

use ruff_python_ast::ModModule;
use ruff_python_ast::token::TokenKind;
use ruff_python_parser::lexer::{Lexer, lex};
use ruff_python_parser::{Mode, parse_module};
use ruff_source_file::LineIndex;
use ruff_text_size::TextSize;

use super::aliases;
use super::flow::Reached;
use crate::domain::files::File;
use crate::ports::source_reader::Unreadable;

/// How deep brackets may stand in each other. No code comes near it, and deeper ones would end the
/// program for lack of stack instead of naming the file.
const DEEPEST: usize = 1_000;

/// A file that is known to be Python.
pub(super) struct Module<'a> {
    /// The tree, with the known names in the place of those that an import gives them.
    pub(super) syntax: ModModule,
    pub(super) reached: Reached,
    source: &'a str,
    lines: LineIndex,
}

impl Module<'_> {
    /// The line that the byte at `offset` stands in, counted from 1.
    pub(super) fn line(&self, offset: TextSize) -> usize {
        self.lines.line_column(offset, self.source).line.get()
    }
}

/// The tree of the file, or where and why it is no Python.
pub(super) fn module(file: &File) -> Result<Module<'_>, Unreadable> {
    let source = std::str::from_utf8(&file.content).map_err(|e| {
        let readable = String::from_utf8_lossy(&file.content[..e.valid_up_to()]);
        at(file, &readable, TextSize::of(&*readable), &e.to_string())
    })?;
    if let Some(offset) = too_deep(lex(source, Mode::Module)) {
        let cause = "brackets stand too deep in each other";
        return Err(at(file, source, offset, cause));
    }
    let parsed = parse_module(source)
        .map_err(|e| at(file, source, e.location.start(), &e.error.to_string()))?;
    let mut syntax = parsed.into_syntax();
    aliases::resolve(&mut syntax);
    Ok(Module {
        reached: Reached::of(&syntax.body),
        syntax,
        source,
        lines: LineIndex::from_source_text(source),
    })
}

/// Where brackets stand deeper than [`DEEPEST`], if anywhere.
fn too_deep(mut lexer: Lexer) -> Option<TextSize> {
    let mut depth = 0_usize;
    loop {
        match lexer.next_token() {
            TokenKind::EndOfFile => return None,
            TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace if depth >= DEEPEST => {
                return Some(lexer.current_range().start());
            }
            TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace => depth += 1,
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }
}

fn at(file: &File, source: &str, offset: TextSize, cause: &str) -> Unreadable {
    let place = LineIndex::from_source_text(source).line_column(offset, source);
    Unreadable {
        file: file.path.clone(),
        line: place.line.get(),
        column: place.column.get(),
        cause: cause.to_owned(),
    }
}
