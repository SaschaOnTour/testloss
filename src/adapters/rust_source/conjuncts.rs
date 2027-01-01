//! Takes the arguments of a contract apart into the conditions that all have to hold.

use proc_macro2::{Group, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{BinOp, Expr, ExprBinary, ExprClosure, ExprLit, Lit, Token};

use super::items::is_punct;
use super::text::normalised;

/// How many signs make a `->`.
const ARROW: usize = 2;

/// One condition, without what formatting and comments change and as it stands in the file.
pub(super) struct Conjunct {
    pub(super) text: String,
    pub(super) shown: String,
}

impl From<TokenStream> for Conjunct {
    fn from(tokens: TokenStream) -> Self {
        let text = normalised(tokens.clone());
        let shown = source_of(tokens).unwrap_or_else(|| text.clone());
        Self { text, shown }
    }
}

/// What stands in the file from the first of the tokens to the last, in one line.
fn source_of(tokens: TokenStream) -> Option<String> {
    let mut tokens = tokens.into_iter();
    let first = tokens.next()?.span();
    let last = tokens.last().map_or(first, |last| last.span());
    let source = first.join(last)?.source_text()?;
    Some(source.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The conditions between the commas and the `&&`, in no order.
pub(super) fn conjuncts(arguments: &Group) -> Vec<Conjunct> {
    let list = Punctuated::<Expr, Token![,]>::parse_terminated;
    if let Ok(list) = Parser::parse2(list, arguments.stream()) {
        return list.into_iter().flat_map(of_expression).collect();
    }
    // `a -> b` is no Rust.
    let tokens: Vec<_> = arguments.stream().into_iter().collect();
    let parts = tokens.split(|token| is_punct(token, ','));
    let parts = parts.filter(|part| !part.is_empty());
    parts.flat_map(implied).collect()
}

/// What `a -> b && c` asks for: `a -> b` and `a -> c`.
fn implied(condition: &[TokenTree]) -> Vec<Conjunct> {
    let mut signs = condition.array_windows();
    let arrow = signs.position(|[one, next]| is_punct(one, '-') && is_punct(next, '>'));
    let (premise, conclusion) = condition.split_at(arrow.map_or(0, |at| at + ARROW));
    let conclusion: TokenStream = conclusion.iter().cloned().collect();
    // What is no expression is one condition as a whole.
    let parts = syn::parse2(conclusion.clone())
        .map_or_else(|_| vec![Conjunct::from(conclusion)], of_expression);
    behind(premise.iter().cloned().collect(), parts)
}

/// What `a && b` asks for, and `|ret| a && b` as `kani` has it: `|ret| a` and `|ret| b`.
fn of_expression(expression: Expr) -> Vec<Conjunct> {
    let (head, condition) = without_head(expression);
    let parts = operands(condition).into_iter();
    let parts = parts.map(|one| Conjunct::from(one.to_token_stream()));
    behind(head, parts.collect())
}

/// What stands in front of the body of a closure, and the body.
fn without_head(expression: Expr) -> (TokenStream, Expr) {
    match expression {
        Expr::Closure(ExprClosure {
            capture,
            inputs_begin,
            inputs,
            inputs_end,
            output,
            body,
            ..
        }) => (
            quote!(#capture #inputs_begin #inputs #inputs_end #output),
            *body,
        ),
        other => (TokenStream::new(), other),
    }
}

/// Each of the parts with what stands in front of them all.
fn behind(head: TokenStream, parts: Vec<Conjunct>) -> Vec<Conjunct> {
    if head.is_empty() {
        return parts;
    }
    let head = Conjunct::from(head);
    let parts = parts.into_iter().map(|part| Conjunct {
        text: format!("{} {}", head.text, part.text),
        shown: format!("{} {}", head.shown, part.shown),
    });
    parts.collect()
}

/// What `&&` joins. A string says why something holds, and asks for nothing.
fn operands(condition: Expr) -> Vec<Expr> {
    let (mut open, mut found) = (vec![condition], Vec::new());
    while let Some(expression) = open.pop() {
        match expression {
            Expr::Binary(ExprBinary {
                left,
                op: BinOp::And(_),
                right,
                ..
            }) => {
                open.push(*left);
                open.push(*right);
            }
            Expr::Paren(inner) => open.push(*inner.expr),
            Expr::Lit(ExprLit {
                lit: Lit::Str(_), ..
            }) => {}
            other => found.push(other),
        }
    }
    found
}
