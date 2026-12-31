//! Whether a `cfg` holds when the tests are built.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

use super::items::{group, is_punct};
use crate::domain::function::Ignored;

/// How much what stands under this condition is left out of a test run.
pub(super) fn left_out(condition: TokenStream) -> Ignored {
    let condition: Vec<_> = condition.into_iter().collect();
    match holds(&condition) {
        Some(true) => Ignored::Never,
        Some(false) => Ignored::Always,
        None => Ignored::Sometimes,
    }
}

/// Nothing if it depends on the machine or on how the build is started.
fn holds(condition: &[TokenTree]) -> Option<bool> {
    let name = condition.first()?.to_string();
    let inner = group(condition.get(1), Delimiter::Parenthesis);
    let inner: Vec<_> = inner
        .map_or(TokenStream::new(), Group::stream)
        .into_iter()
        .collect();
    let parts = inner.split(|token| is_punct(token, ','));
    let parts = parts.filter(|part| !part.is_empty()).map(holds);
    match name.as_str() {
        "test" | "true" => Some(true),
        "false" => Some(false),
        "not" => holds(&inner).map(|holds| !holds),
        "all" => decided_by(false, parts),
        "any" => decided_by(true, parts),
        _ => None,
    }
}

/// One part with the value `deciding` is enough for it, and otherwise all have to be known.
fn decided_by(deciding: bool, parts: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let mut all_known = true;
    for part in parts {
        match part {
            Some(value) if value == deciding => return Some(deciding),
            Some(_) => {}
            None => all_known = false,
        }
    }
    all_known.then_some(!deciding)
}
