//! Finds the functions in Rust source.
//!
//! They are read from the tokens and not from a syntax tree: a tree holds the body of `proptest!`
//! and of every other macro as tokens anyway, and tests and assertions stand there too (ADR 1).
//! The tree is only built to tell whether the file is Rust at all.

mod attributes;
mod items;
mod parse;
mod text;
mod vocabulary;
mod walk;

pub(crate) use vocabulary::Vocabulary;

use crate::domain::files::File;
use crate::domain::function::Function;
use crate::ports::source_reader::{SourceReader, Unreadable};

/// Reads Rust.
#[derive(Debug, Default)]
pub(crate) struct RustReader {
    pub(crate) vocabulary: Vocabulary,
}

impl SourceReader for RustReader {
    fn functions(&self, file: &File) -> Result<Vec<Function>, Unreadable> {
        let tokens = parse::tokens(file)?;
        Ok(walk::functions(tokens, &file.path, &self.vocabulary))
    }
}
