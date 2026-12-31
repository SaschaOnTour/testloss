//! What a loss is. Nothing here knows git, a parser or an output format.

pub(crate) mod compare;
pub(crate) mod files;
pub(crate) mod finding;
pub(crate) mod function;
pub(crate) mod language;
mod losses;
mod multiset;
mod pairing;
mod renames;
pub(crate) mod source;
mod successors;
mod tables;

#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;
