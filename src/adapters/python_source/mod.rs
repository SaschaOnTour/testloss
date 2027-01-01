//! Finds the functions in Python source, with the parser of Ruff.

mod aliases;
mod bound;
mod classes;
mod conftest;
mod flow;
mod marks;
mod names;
mod parse;
mod pattern;
mod skips;
mod text;
mod vocabulary;
mod walk;

use conftest::Conftest;
use vocabulary::Vocabulary;

use crate::domain::files::File;
use crate::domain::function::LeftOut;
use crate::domain::source::{ByFile, Source};
use crate::ports::run_rules::RunRules;
use crate::ports::source_reader::{SourceReader, Unreadable, all_or_unreadable};

/// Reads Python.
#[derive(Debug, Default)]
pub(crate) struct PythonReader {
    /// Functions that assert, beside the known ones.
    pub(crate) assertions: Vec<String>,
}

impl SourceReader for PythonReader {
    fn source(&self, file: &File) -> Result<Source, Unreadable> {
        let module = parse::module(file)?;
        let vocabulary = Vocabulary {
            assertions: &self.assertions,
        };
        Ok(Source {
            file: file.path.clone(),
            functions: walk::functions(&module, &file.path, vocabulary),
            parts: Vec::new(),
        })
    }
}

impl RunRules for PythonReader {
    fn is_manifest(&self, path: &str) -> bool {
        path.rsplit('/').next() == Some(conftest::NAME)
    }

    fn left_out(&self, sources: &[Source], manifests: &[&File]) -> Result<ByFile, Vec<Unreadable>> {
        let read = |file: &&File| Ok(Conftest::of(&parse::module(file)?, &file.path));
        let conftests = all_or_unreadable(manifests.iter().map(read))?;
        let of_file = |source: &Source| {
            let all = conftests.iter().map(|one| one.left_out(&source.file));
            let worst = all.fold(LeftOut::default(), LeftOut::or_worse);
            (source.file.clone(), worst)
        };
        Ok(sources.iter().map(of_file).collect())
    }
}
