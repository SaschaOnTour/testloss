//! Finds the functions in Rust source.
//!
//! They are read from the tokens and not from a syntax tree: a tree holds the body of `proptest!`
//! and of every other macro as tokens anyway, and tests and assertions stand there too (ADR 1).
//! The tree tells whether the file is Rust at all, and which places of it are never reached.

mod around;
mod attributes;
mod calls;
mod condition;
mod conjuncts;
mod contract;
mod files;
mod flow;
mod items;
mod manifest;
mod owner;
mod parse;
mod text;
mod tokens;
mod vocabulary;
mod walk;

use manifest::Package;
pub(crate) use vocabulary::Vocabulary;

use crate::domain::files::File;
use crate::domain::function::LeftOut;
use crate::domain::source::{ByFile, Source, taken_in};
use crate::ports::run_rules::RunRules;
use crate::ports::source_reader::{SourceReader, Unreadable, all_or_unreadable};

/// Reads Rust.
#[derive(Debug, Default)]
pub(crate) struct RustReader {
    pub(crate) vocabulary: Vocabulary,
}

impl SourceReader for RustReader {
    fn source(&self, file: &File) -> Result<Source, Unreadable> {
        let (tokens, tree) = parse::parsed(file)?;
        let reach = flow::reach(&tree);
        Ok(walk::source(tokens, &reach, &file.path, &self.vocabulary))
    }
}

impl RunRules for RustReader {
    fn is_manifest(&self, path: &str) -> bool {
        path.rsplit('/').next() == Some(manifest::NAME)
    }

    /// The files that no crate takes in, or only under a condition. Where there is no package,
    /// nothing says so, and no file is left out.
    fn left_out(&self, sources: &[Source], manifests: &[&File]) -> Result<ByFile, Vec<Unreadable>> {
        let packages = all_or_unreadable(manifests.iter().map(|file| Package::read(file)))?;
        let packages: Vec<_> = packages.into_iter().flatten().collect();
        let root = |source: &Source| Package::root(&packages, &source.file);
        let roots = sources
            .iter()
            .filter_map(|source| Some((source.file.clone(), root(source)?)));
        let taken_in = taken_in(sources, &roots.collect());
        let of_file = |source: &Source| {
            let known = taken_in.get(&source.file).cloned();
            let left_out = known.unwrap_or_else(|| LeftOut::always(NO_MOD));
            (source.file.clone(), left_out)
        };
        Ok(sources.iter().map(of_file).collect())
    }
}

const NO_MOD: &str = "no `mod` takes this file into a crate";
