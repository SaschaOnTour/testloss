//! The configuration a run works with.

/// Which file the configuration was read from, and what stood in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InUse {
    /// The file as it is called in the report.
    pub(crate) file: String,
    /// Where it stands in the repository, unless it stands elsewhere or is only a link.
    pub(crate) path: Option<String>,
    /// What stood in it, or nothing where the project has none.
    pub(crate) content: Option<Vec<u8>>,
}
