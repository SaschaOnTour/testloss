//! Finds the tests in shell scripts, with the parser of the Brush shell.
//!
//! Three forms are read: functions named `test_…`, `@test` in bats files, and calls of the helpers
//! that the configuration names.

mod bats;
mod calls;
mod commands;
mod flow;
mod nesting;
mod own_parts;
mod parse;
mod parts;
mod said;
mod substitutions;
mod walk;
mod words;

use crate::domain::files::File;
use crate::domain::source::Source;
use crate::ports::path_rules::HelperNames;
use crate::ports::source_reader::{SourceReader, Unreadable};

/// Reads shell.
pub(crate) struct ShellReader<'a> {
    /// Commands that assert, beside the known ones.
    pub(crate) assertions: Vec<String>,
    /// Says which helpers a file's cases are calls of.
    pub(crate) names: &'a dyn HelperNames,
}

impl SourceReader for ShellReader<'_> {
    fn source(&self, file: &File) -> Result<Source, Unreadable> {
        let source = parse::text(file)?;
        let script = bats::script(&file.path, source);
        let program = parse::program(&file.path, &script.source)?;
        let vocabulary = walk::Vocabulary {
            helpers: self.names.helpers(&file.path),
            assertions: &self.assertions,
        };
        Ok(Source {
            file: file.path.clone(),
            functions: walk::functions(&program, &file.path, &script, &vocabulary),
            parts: Vec::new(),
        })
    }
}
