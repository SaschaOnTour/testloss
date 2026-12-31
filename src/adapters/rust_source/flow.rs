//! Which statements of a block are never reached.

use proc_macro2::TokenTree;

use super::items::{is_brace, is_punct};

/// How many tokens of the block come before what a `return` cuts off.
pub(super) fn reached(block: &[TokenTree]) -> usize {
    let begins = |index: usize| {
        let before = index.checked_sub(1).and_then(|before| block.get(before));
        before.is_none_or(|token| is_brace(token) || is_punct(token, ';'))
    };
    let is_return = |token: &TokenTree| matches!(token, TokenTree::Ident(word) if word == "return");
    let mut tokens = block.iter().enumerate();
    let leaves = tokens.any(|(index, token)| is_return(token) && begins(index));
    // What is returned is still computed.
    let end = tokens.find(|(_, token)| is_punct(token, ';'));
    end.filter(|_| leaves)
        .map_or(block.len(), |(index, _)| index)
}
