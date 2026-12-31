//! The doors for the fuzz targets in `fuzz/`; no released build holds them.
//!
//! A target checks nothing by itself: the contracts do.

#[cfg(test)]
mod tests;

use crate::adapters::git;
use crate::adapters::python_source::PythonReader;
use crate::adapters::rust_source::RustReader;
use crate::adapters::shell_source::ShellReader;
use crate::domain::compare::compare;
use crate::domain::files::File;
use crate::ports::path_rules::HelperNames;
use crate::ports::source_reader::SourceReader;

/// Reads any bytes as Rust.
pub fn rust_source(content: &[u8]) {
    read(&RustReader::default(), content);
}

/// Reads any bytes as Python.
pub fn python_source(content: &[u8]) {
    read(&PythonReader::default(), content);
}

/// Reads any bytes as bats, in which every form of a test in shell can stand.
pub fn shell_source(content: &[u8]) {
    let reader = ShellReader {
        assertions: Vec::new(),
        names: &Run,
    };
    read(&reader, content);
}

/// Every file may call the helper `run`.
struct Run;

impl HelperNames for Run {
    fn helpers(&self, _: &str) -> Vec<&str> {
        vec!["run"]
    }
}

/// What can be read has lost nothing against itself (INV-5, INV-8).
fn read(reader: &dyn SourceReader, content: &[u8]) {
    let file = File {
        path: "a.bats".to_owned(),
        content: content.to_owned(),
    };
    if let Ok(functions) = reader.functions(&file) {
        std::hint::black_box(compare(&functions, &functions));
    }
}

/// Reads any bytes as what git answers (INV-8).
pub fn git_answers(content: &[u8]) {
    git::read_answers(content);
}
