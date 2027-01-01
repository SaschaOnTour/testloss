//! Methods of one name belong to what their `impl` or `trait` is for, and so do their contracts (INV-11,
//! INV-14).

use super::support::Repo;

const NONE: [&str; 0] = [];

fn found(before: &str, after: &str) -> Vec<String> {
    Repo::changed(&[("a.rs", before)], &[("a.rs", after)]).findings_without_lines()
}

/// What an `impl` can begin with, and the trait and the type with more of them afterwards.
const HEADERS: &[&str] = &[
    "impl A",
    "impl<K, V> Map<K, V>",
    "impl<K> Map<K> where K: Ord, u8: Copy",
    "impl From<Result<A, B>> for C",
    "impl A<{ 3 }>",
    "unsafe impl<'a> T for &'a [u8; 2]",
    "impl T for fn(u8, u8) -> u8",
];

#[test]
fn an_invariant_is_read_above_every_form_of_impl() {
    for header in HEADERS {
        let source = |above: &str| format!("{above}\n{header} {{ fn f(&self) {{ x }} }}\n");
        let with = source("#[invariant(self.a)]");
        assert_eq!(
            found(&with, &source("")),
            ["weaker_contract f a.rs new"],
            "{header}"
        );
        assert_eq!(found(&source(""), &with), NONE, "{header}");
        let at_the_method = with
            .replace("#[invariant(self.a)]\n", "")
            .replace("fn f", "#[invariant(self.a)] fn f");
        assert_eq!(found(&at_the_method, &with), NONE, "{header}");
        assert_eq!(found(&with, &at_the_method), NONE, "{header}");
    }
}

#[test]
fn a_test_in_an_impl_that_is_not_built_does_not_run() {
    for header in HEADERS {
        let source =
            |above: &str| format!("{above}\n{header} {{ #[test] fn t() {{ assert!(x); }} }}\n");
        let expected = ["test_ignored t a.rs new"];
        assert_eq!(
            found(&source(""), &source("#[cfg(any())]")),
            expected,
            "{header}"
        );
    }
}

/// `contracts` leaves functions without `self` out.
#[test]
fn an_invariant_of_an_impl_holds_only_where_there_is_a_self() {
    let source =
        |above: &str, argument: &str| format!("{above}\nimpl A {{ fn f({argument}) {{ x }} }}\n");
    let invariant = "#[invariant(self.a)]";
    for with_self in [
        "self",
        "&self",
        "&'a mut self, b: u8",
        "mut self",
        "self: Box<Self>",
        "#[x] &self",
    ] {
        let gone = ["weaker_contract f a.rs new"];
        assert_eq!(
            found(&source(invariant, with_self), &source("", with_self)),
            gone,
            "{with_self}"
        );
        assert_eq!(
            found(&source(invariant, with_self), &source(invariant, "a: &A")),
            gone,
            "{with_self}"
        );
    }
    for without in [
        "",
        "a: &Self",
        "a: self::B",
        "a: u8, b: fn(self::B)",
        "(a, b): (u8, u8)",
    ] {
        assert_eq!(
            found(&source(invariant, without), &source("", without)),
            NONE,
            "{without}"
        );
    }
}

/// Its arguments are not the first thing in parentheses, and in a macro it can end where the macro does.
#[test]
fn a_self_is_found_behind_every_form_of_header() {
    for function in [
        "fn f<F: Fn(u8) -> u8>(&self, with: F) { x }",
        "fn f<const N: usize>(self: [Self; N]) where [u8; { N }]: Sized { x }",
        "fn f(&self);",
        "m!(fn f(&self));",
    ] {
        let source = |above: &str| format!("{above}\nimpl A {{ {function} }}\n");
        let gone = ["weaker_contract f a.rs new"];
        assert_eq!(
            found(&source("#[invariant(self.a)]"), &source("")),
            gone,
            "{function}"
        );
    }
}

/// Two types whose methods have one name, and often one body.
fn two(first: &str, second: &str) -> String {
    let (a, b) = (
        format!("{first} fn f(&self) -> u8"),
        format!("{second} fn f(&self) -> u8"),
    );
    format!("impl A {{ {a} {{ self.0 }} }}\nimpl<K, V> B<K, V> {{ {b} {{ self.0 }} }}\n")
}

#[test]
fn a_method_of_another_type_is_another_one() {
    let weaker = ["weaker_contract f a.rs new"];
    let (less, more) = ("#[ensures(ret < 9)]", "#[ensures(ret < 9 && ret > 1)]");
    let alone = format!("impl A {{ {less} fn f(&self) -> u8 {{ self.0 }} }}\n");
    for (before, after, expected) in [
        // The other one is new, has more than before, or is no longer there.
        (&alone, &two(less, ""), &NONE[..]),
        (
            &two("#[requires(p)]", ""),
            &alone.replace(less, "#[requires(p)]"),
            &NONE,
        ),
        (&two("", less), &two("#[ensures(ret < 20)]", less), &NONE),
        (&two(less, less), &two(less, more), &NONE),
        // What one of them gained makes up for nothing that the other one lost.
        (&two(less, ""), &two("", less), &weaker),
        (&two(more, less), &two(less, more), &weaker),
    ] {
        assert_eq!(found(before, after), expected, "{before} {after}");
    }
}

#[test]
fn a_function_behind_an_impl_does_not_belong_to_it() {
    let source = |method: &str, function: &str| {
        format!("impl A {{ {method} fn f() {{ x }} }}\n{function} fn f() {{ x }}\n")
    };
    let contract = "#[ensures(a)]";
    let weaker = ["weaker_contract f a.rs new"];
    assert_eq!(found(&source(contract, ""), &source("", contract)), weaker);
    // Nor does what stands in a module behind it.
    let source = |before: &str, function: &str, inner: &str| {
        format!("{before}{function} fn f() {{ x }}\nmod m {{ {inner} fn f() {{ x }} }}\n")
    };
    let after = source("impl A {}\n", "", contract);
    assert_eq!(found(&source("", contract, ""), &after), weaker);
}

#[test]
fn a_method_of_another_trait_is_another_one_though_neither_has_a_body() {
    let queue = "pub trait Queue<T, U>: A { #[ensures(ret < 9)] fn pop(&mut self) -> u8; }\n";
    let stack = "pub unsafe trait Stack { fn pop(&mut self) -> u8; }\n";
    assert_eq!(found(queue, &format!("{stack}{queue}")), NONE);
    assert_eq!(found(&format!("{stack}{queue}"), queue), NONE);
    let swapped = format!("{stack}{queue}")
        .replace("#[ensures(ret < 9)]", "")
        .replace("Stack { ", "Stack { #[ensures(ret < 9)] ");
    assert_eq!(
        found(&format!("{stack}{queue}"), &swapped),
        ["weaker_contract pop a.rs new"]
    );
}

/// Such a type has no name but all of it.
#[test]
fn a_type_that_a_trait_names_is_known_by_all_of_it() {
    let of = |source: &str, contract: &str| {
        format!("impl T for <{source} as X>::C {{ {contract} fn f() {{ x }} }}\n")
    };
    let contract = "#[ensures(a)]";
    let (before, after) = (
        of("A", contract) + &of("B", ""),
        of("A", "") + &of("B", contract),
    );
    assert_eq!(found(&before, &after), ["weaker_contract f a.rs new"]);
}

#[test]
fn a_trait_stays_the_same_when_it_asks_for_another_one() {
    let (before, after) = (
        "trait T { fn f() { x } }",
        "trait T: A { #[requires(p)] fn f() { y } }",
    );
    assert_eq!(found(before, after), ["weaker_contract f a.rs new"]);
}

/// Two types of one name, or one type for two kinds of values. Which is which only all of it says.
#[test]
fn a_contract_that_went_to_a_type_of_the_same_name_is_lost() {
    for (one, other) in [("a::T", "b::T"), ("T<u8>", "T<bool>")] {
        let both = |first: &str, second: &str| {
            let method = |of: &str, above: &str| {
                format!("impl {of} {{ {above} fn f(&self) -> u8 {{ 0 }} }}\n")
            };
            method(one, first) + &method(other, second)
        };
        let contract = "#[ensures(ret > 0)]";
        let weaker = ["weaker_contract f a.rs new"];
        assert_eq!(found(&both(contract, ""), &both("", contract)), weaker);
    }
}

/// Where no type is written as it was, its name is what is left.
#[test]
fn a_contract_that_went_to_another_type_is_lost_though_both_got_a_parameter() {
    let one =
        |of: &str, above: &str| format!("impl {of} {{ {above} fn f(&self) -> u8 {{ 0 }} }}\n");
    let contract = "#[ensures(ret > 0)]";
    let weaker = ["weaker_contract f a.rs new"];
    let before = one("A", contract) + &one("B", "");
    let after = one("A<u8>", "") + &one("B<u8>", contract);
    assert_eq!(found(&before, &after), weaker);
}

/// The one that still holds all of it is the old one, before another one that is written as it was.
#[test]
fn a_type_that_got_a_parameter_keeps_its_contract_beside_a_new_one() {
    let one = |of: &str, above: &str, body: u8| {
        format!("impl {of} {{ {above} fn f(&self) -> u8 {{ {body} }} }}\n")
    };
    let contract = "#[ensures(ret > 0)]";
    let before = one("A", contract, 1);
    let after = one("A", "#[ensures(ret < 9)]", 2) + &one("A<u8>", contract, 3);
    assert_eq!(found(&before, &after), NONE);
}

/// The names of its parameters do not make it another type, but those of the trait another trait.
#[test]
fn a_type_is_known_by_its_name_and_a_trait_by_all_of_it() {
    let map = |parameters: &str, body: &str| {
        format!(
            "impl<{parameters}> m::Map<{parameters}> {{ #[requires(p)] fn f() {{ {body} }} }}\n"
        )
    };
    let without = map("K", "x").replace("#[requires(p)] ", "");
    assert_eq!(
        found(&without, &map("K, V", "y")),
        ["weaker_contract f a.rs new"]
    );
    let from = |source: &str, contract: &str| {
        format!("impl From<{source}> for C {{ {contract} fn from() {{ x }} }}\n")
    };
    let both = |a: &str, b: &str| from("A", a) + &from("B", b);
    let (one, two) = ("#[ensures(a)]", "#[ensures(b)]");
    assert_eq!(found(&both(one, two), &both(two, one)).len(), 2);
    assert_eq!(
        found(&both(one, two), &(from("B", two) + &from("A", one))),
        NONE
    );
}

/// As with two functions for two kinds of builds. Nothing but their contracts tells them apart.
#[test]
fn of_two_that_stand_in_one_place_each_keeps_its_contract() {
    let one = |above: &str| format!("{above}\nfn f() {{ x }}\n");
    let (a, b) = (one("#[ensures(a)]"), one("#[ensures(b)]"));
    assert_eq!(found(&(a.clone() + &b), &(b.clone() + &a)), NONE);
    assert_eq!(found(&a, &(one("") + &a)), NONE);
    assert_eq!(found(&(one("") + &a), &a), NONE);
}
