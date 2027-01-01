//! What a loss is. Nothing here knows git, a parser or an output format.

pub(crate) mod choice;
pub(crate) mod compare;
pub(crate) mod condition;
pub(crate) mod contract;
pub(crate) mod course;
mod fates;
pub(crate) mod files;
pub(crate) mod finding;
pub(crate) mod function;
mod joins;
pub(crate) mod language;
mod likeness;
mod losses;
mod matching;
mod multiset;
mod pairing;
pub(crate) mod reach;
mod renames;
pub(crate) mod source;
mod successors;
mod tables;

#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;
