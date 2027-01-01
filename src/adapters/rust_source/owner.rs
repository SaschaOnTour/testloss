//! What a method belongs to, as the header of its `impl` or `trait` says.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{ItemImpl, Type};

use super::text::normalised;
use super::tokens::{group, is_punct, outside_angles};

pub(super) struct Owner {
    /// The name of the trait, or that of the type and with it the trait that the `impl` is of.
    pub(super) name: String,
    /// The same with all of the type: `a::T<u8>` and not `T`.
    pub(super) written: String,
}

impl Owner {
    pub(super) fn of(header: &[TokenTree]) -> Self {
        match header {
            [TokenTree::Ident(word), TokenTree::Ident(name), ..] if word == "trait" => {
                Self::named(name.to_string())
            }
            _ => of_impl(header.iter().cloned().collect()),
        }
    }

    fn named(name: String) -> Self {
        Self {
            written: name.clone(),
            name,
        }
    }
}

fn of_impl(mut header: TokenStream) -> Owner {
    let as_written = normalised(header.clone());
    let body = Group::new(Delimiter::Brace, TokenStream::new());
    header.extend([TokenTree::Group(body)]);
    // In a macro it can have a `$name`.
    let Ok(block) = syn::parse2::<ItemImpl>(header) else {
        return Owner::named(as_written);
    };
    let of = block.trait_.map_or(String::new(), |(of, _)| {
        format!("{} for ", normalised(of.to_token_stream()))
    });
    Owner {
        name: format!("{of}{}", type_name(&block.self_ty)),
        written: format!("{of}{}", normalised(block.self_ty.to_token_stream())),
    }
}

/// The last name of its path. It stays the same type when it gets another parameter.
fn type_name(of: &Type) -> String {
    match of {
        Type::Path(path) => {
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
