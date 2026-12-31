//! What a normal run of the tests leaves out, where files beside the source say so.

use super::source_reader::Unreadable;
use crate::domain::files::File;
use crate::domain::source::{ByFile, Source};

/// The rules of the program that runs the tests of one language.
pub(crate) trait RunRules: Send + Sync {
    /// Whether the file says which source files a run takes in.
    fn is_manifest(&self, path: &str) -> bool;

    /// How far a run leaves out each of the files.
    fn left_out(&self, sources: &[Source], manifests: &[&File]) -> Result<ByFile, Vec<Unreadable>>;
}
