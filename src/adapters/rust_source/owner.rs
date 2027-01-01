//! What a method belongs to, as the header of its `impl` or `trait` says.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{ItemImpl, Type};

use super::text::normalised;
use super::tokens::{group, is_punct, outside_angles};

/// The name of the trait, or that of the type and with it the trait that the `impl` is of.
pub(super) fn owner(header: &[TokenTree]) -> String {
    match header {
        [TokenTree::Ident(word), TokenTree::Ident(name), ..] if word == "trait" => name.to_string(),
        _ => of_impl(header.iter().cloned().collect()),
    }
}

fn of_impl(mut header: TokenStream) -> String {
    let as_written = normalised(header.clone());
    let body = Group::new(Delimiter::Brace, TokenStream::new());
    header.extend([TokenTree::Group(body)]);
    // In a macro it can have a `$name`.
    let Ok(block) = syn::parse2::<ItemImpl>(header) else {
        return as_written;
    };
    let name = type_name(&block.self_ty);
    block.trait_.map_or(name.clone(), |(of, _)| {
        format!("{} for {name}", normalised(of.to_token_stream()))
    })
}

/// The last name of its path. It stays the same type when it gets another parameter.
fn type_name(of: &Type) -> String {
    match of {
        Type::Path(path) if path.qself.is_none() => {
            let last = path.path.segments.last();
            last.map_or(String::new(), |last| last.ident.to_string())
        }
        other => normalised(other.to_token_stream()),
    }
}

/// Whether a function with this header is called on a value: `self` is its first argument, whatever its type.
/// The first group is that of the arguments, but for those of a bound between `<` and `>`.
pub(super) fn takes_self(header: &[TokenTree]) -> bool {
    let arguments = outside_angles(header, |token| matches!(token, TokenTree::Group(_)));
    let arguments = group(
        arguments.and_then(|at| header.get(at)),
        Delimiter::Parenthesis,
    );
    let arguments = arguments.map_or_else(TokenStream::new, Group::stream);
    let mut pattern = arguments
        .into_iter()
        .take_while(|token| !is_punct(token, ',') && !is_punct(token, ':'));
    pattern.any(|token| matches!(token, TokenTree::Ident(word) if word == "self"))
}
