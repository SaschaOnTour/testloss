//! A script that writes a file and then has a shell run it may run parts of itself that way, those
//! behind its `exit` included.

use std::collections::BTreeSet;

use brush_parser::ast::{IoFileRedirectKind, IoFileRedirectTarget, IoRedirect, SimpleCommand};

use super::words::redirects;

const SHELLS: [&str; 4] = ["source", ".", "bash", "sh"];

/// What the script did so far.
#[derive(Default)]
pub(super) struct OwnParts {
    written: BTreeSet<String>,
    may_run: bool,
}

impl OwnParts {
    /// Whether a shell was given a file that the script wrote.
    pub(super) fn may_run(&self) -> bool {
        self.may_run
    }

    pub(super) fn note(&mut self, words: &[String], command: &SimpleCommand) {
        let is_shell = words
            .iter()
            .take(1)
            .any(|name| SHELLS.contains(&name.as_str()));
        self.may_run |= is_shell && words.iter().any(|word| self.written.contains(word));
        let written = redirects(command).filter_map(written).map(str::to_owned);
        self.written.extend(written);
    }
}

/// Whether a later command can read what this one writes.
pub(super) fn writes_a_file(command: &SimpleCommand) -> bool {
    redirects(command).any(|redirect| written(redirect).is_some())
}

fn written(redirect: &IoRedirect) -> Option<&str> {
    use IoFileRedirectKind::{Append, Clobber, Write};
    match redirect {
        IoRedirect::File(_, Write | Append | Clobber, IoFileRedirectTarget::Filename(file))
        | IoRedirect::OutputAndError(file, _) => Some(&file.value),
        _ => None,
    }
}
