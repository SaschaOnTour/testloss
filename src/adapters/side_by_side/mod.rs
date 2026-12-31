//! Reads many source files at once.

use std::num::NonZero;
use std::thread::available_parallelism;

use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuildError, ThreadPoolBuilder};

use crate::domain::files::File;
use crate::domain::source::Source;
use crate::ports::source_reader::{Reading, SourceReader, Unreadable, all_or_unreadable};

/// The threads the files are read on.
#[derive(Debug)]
pub(crate) struct SideBySide {
    threads: ThreadPool,
}

impl SideBySide {
    /// Nested code is read by recursion, which the usual stack would not hold down to the depth
    /// at which the readers refuse a file.
    const STACK_BYTES: usize = 64 * 1024 * 1024;
    /// More bring no more speed, but each needs its stack.
    const MOST_THREADS: usize = 8;

    pub(crate) fn new() -> Result<Self, ThreadPoolBuildError> {
        let cores = available_parallelism().map_or(Self::MOST_THREADS, NonZero::get);
        let threads = ThreadPoolBuilder::new()
            .num_threads(cores.min(Self::MOST_THREADS))
            .stack_size(Self::STACK_BYTES)
            .build()?;
        Ok(Self { threads })
    }
}

impl Reading for SideBySide {
    fn all(
        &self,
        reader: &dyn SourceReader,
        files: &[&File],
    ) -> Result<Vec<Source>, Vec<Unreadable>> {
        let read = || files.par_iter().map(|file| reader.source(file)).collect();
        let read: Vec<_> = self.threads.install(read);
        all_or_unreadable(read)
    }
}
