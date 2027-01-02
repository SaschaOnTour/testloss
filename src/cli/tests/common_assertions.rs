//! A vanished test whose assertions others hold too, and the new test that may be the old one (INV-11).

use super::support::Repo;

fn test(name: &str, body: &str) -> String {
    format!("#[test]\nfn {name}() {{\n{body}\n}}\n")
}

/// The renames and the findings, if `old` has become `new` beside what stays as it is.
fn beside(stays: &str, old: &str, new: &str) -> (usize, String) {
    let [before, after] = [test("a", old), test("b", new)].map(|one| format!("{one}{stays}"));
    let repo = Repo::changed(&[("src/lib.rs", &before)], &[("src/lib.rs", &after)]);
    (repo.renames().len(), repo.run().stdout)
}

#[test]
fn an_assertion_that_others_have_too_does_not_tell_a_rename() {
    let old = "let result = parse(\"\"); assert!(result.is_err());";
    let new = "let s = Socket::new(); let result = s.connect(); assert!(result.is_err());";
    let stays = test("c", "let result = read(0); assert!(result.is_err());");
    let (renames, text) = beside(&stays, old, new);
    assert_eq!(renames, 0);
    assert!(
        text.contains("  a: test vanished\n  perhaps now: b (src/lib.rs:2)\n"),
        "{text}"
    );
    // Nobody else has it, so what was written anew around it does not matter.
    assert_eq!(beside(&test("c", "assert!(x);"), old, new).0, 1);
    // Nobody else has both.
    let both = |body: &str| format!("{body} assert!(x);");
    let others = stays + &test("d", "assert!(x);");
    assert_eq!(beside(&others, &both(old), &both(new)).0, 1);
}

#[test]
fn a_test_with_a_common_assertion_is_known_by_its_body() {
    let stays = test("c", "assert!(result.is_err());");
    let body =
        |word: &str| format!("let result = read(1, 2, 3, {word}); assert!(result.is_err());");
    assert_eq!(beside(&stays, &body("4"), &body("4")).0, 1);
    // Of ten words one is another, and then a second one.
    assert_eq!(beside(&stays, &body("4"), &body("5")).0, 1);
    assert_eq!(
        beside(&stays, &body("4"), &body("5").replace('1', "6")).0,
        0
    );
    // Of nineteen words seventeen are the same, which is a little too little.
    let long = |own: &str| body(&format!("4, 5, 6, 7, 8, 9, 10, 11, {own}"));
    assert_eq!(beside(&stays, &long("12, 13"), &long("14, 15")).0, 0);
}

#[test]
fn a_vanished_helper_names_what_it_may_be_called_now() {
    let helper = |name: &str, body: &str| format!("fn {name}() {{ {body} assert!(x); }}\n");
    let stays = helper("c", "g();");
    let before = helper("a", "let one = two(three);") + &stays;
    let after = helper("b", "four(five, six);") + &stays;
    let repo = Repo::changed(&[("src/lib.rs", &before)], &[("src/lib.rs", &after)]);
    let text = repo.run().stdout;
    assert!(
        text.contains("asserting helper vanished, 1 → 0\n  perhaps now: b (src/lib.rs:1)\n"),
        "{text}"
    );
}

/// One that stands for another old one is no guess for this one.
#[test]
fn a_new_test_that_is_taken_is_not_named_as_a_guess() {
    let stays = test("c", "assert!(x);");
    let old = [
        test("a", "one(1); assert!(x);"),
        test("b", "two(2); assert!(x);"),
        stays.clone(),
    ]
    .concat();
    let new = [test("d", "two(2); assert!(x);"), stays].concat();
    let repo = Repo::changed(&[("src/lib.rs", &old)], &[("src/lib.rs", &new)]);
    assert_eq!(repo.renames(), ["b src/lib.rs:6 -> d src/lib.rs:2"]);
    assert!(!repo.run().stdout.contains("perhaps now"));
}
