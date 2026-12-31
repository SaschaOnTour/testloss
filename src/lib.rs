//! `testloss` lists the tests and assertions a Rust change has lost.
//!
//! It compares whole test functions by name between an older git revision and the working tree.
//! This crate is the program; nothing here is meant as a library, and only [`run`] is public.

mod adapters;
mod app;
mod cli;
mod domain;
mod ports;

#[cfg(any(fuzzing, test))]
pub mod fuzzing;

pub use cli::run;
