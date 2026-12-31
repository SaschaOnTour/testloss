//! The words of a command.

use std::iter::once;

use brush_parser::ast::{CommandPrefixOrSuffixItem, IoRedirect, SimpleCommand, Word};

/// The name of the command and its arguments as they are written, without redirections.
pub(super) fn words(name: &Word, command: &SimpleCommand) -> Vec<String> {
    let behind = command.suffix.iter().flat_map(|suffix| &suffix.0);
    let arguments = behind.filter_map(|item| match item {
        CommandPrefixOrSuffixItem::Word(word)
        | CommandPrefixOrSuffixItem::AssignmentWord(_, word) => Some(word.value.clone()),
        CommandPrefixOrSuffixItem::ProcessSubstitution(..) => Some(item.to_string()),
        CommandPrefixOrSuffixItem::IoRedirect(_) => None,
    });
    once(name.value.clone()).chain(arguments).collect()
}

/// Where the command sends what it writes or takes what it reads.
pub(super) fn redirects(command: &SimpleCommand) -> impl Iterator<Item = &IoRedirect> {
    let behind = command.suffix.iter().flat_map(|suffix| &suffix.0);
    behind.filter_map(|item| match item {
        CommandPrefixOrSuffixItem::IoRedirect(redirect) => Some(redirect),
        _ => None,
    })
}
