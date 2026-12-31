//! Finds the functions in Python source, with the parser of Ruff.

mod marks;
mod parse;
mod text;
mod vocabulary;
mod walk;

use vocabulary::Vocabulary;

use crate::domain::files::File;
use crate::domain::function::Function;
use crate::ports::source_reader::{SourceReader, Unreadable};

/// Reads Python.
#[derive(Debug, Default)]
pub(crate) struct PythonReader {
    /// Functions that assert, beside the known ones.
    pub(crate) assertions: Vec<String>,
}

impl SourceReader for PythonReader {
    fn functions(&self, file: &File) -> Result<Vec<Function>, Unreadable> {
        let module = parse::module(file)?;
        let vocabulary = Vocabulary {
            assertions: &self.assertions,
        };
        Ok(walk::functions(&module, &file.path, vocabulary))
    }
}
