//! Whether a `cfg` holds when the tests are built.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

use super::items::{group, is_punct};
use crate::domain::choice::{all, any};
use crate::domain::function::Ignored;

/// When a condition holds while the tests are built. The order is that of how often.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Holds {
    Never,
    /// It depends on the machine or on how the build is started.
    Sometimes,
    Always,
}

impl Holds {
    /// When the condition holds.
    pub(super) fn of(condition: &[TokenTree]) -> Self {
        match holds(condition) {
            Some(true) => Self::Always,
            Some(false) => Self::Never,
            None => Self::Sometimes,
        }
    }

    /// How far a test is left out by what is there only where this holds.
    pub(super) fn ignores(self) -> Ignored {
        match self {
            Self::Never => Ignored::Never,
            Self::Sometimes => Ignored::Sometimes,
            Self::Always => Ignored::Always,
        }
    }

    /// How far a test is left out that is there only where this holds.
    pub(super) fn leaves_out(self) -> Ignored {
        match self {
            Self::Never => Ignored::Always,
            Self::Sometimes => Ignored::Sometimes,
            Self::Always => Ignored::Never,
        }
    }
}

/// Whether the condition of a `cfg(…)` holds, if that is the same in every build.
pub(super) fn truth(attribute: &Group) -> Option<bool> {
    let tokens: Vec<_> = attribute.stream().into_iter().collect();
    let condition = group(tokens.get(1), Delimiter::Parenthesis)?;
    holds(&condition.stream().into_iter().collect::<Vec<_>>())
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
    let parts: Vec<_> = parts.collect();
    match name.as_str() {
        "test" | "true" => Some(true),
        "false" => Some(false),
        "not" => holds(&inner).map(|holds| !holds),
        "all" => all(&parts),
        "any" => any(&parts),
        _ => None,
    }
}
