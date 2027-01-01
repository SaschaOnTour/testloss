//! The program as its user runs it, against real repositories. What it finds in the code of two
//! trees is tested in `src/cli/tests`, without git and the disk.

mod configuration;
mod errors;
mod inputs;
#[path = "../../src/cli/tests/lines.rs"]
mod lines;
mod output;
mod support;
mod trees;
