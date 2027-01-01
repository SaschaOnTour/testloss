//! Several old tests that became one, and namesakes of which only the state differs (INV-3, INV-11).

use super::support::Repo;

/// A test with one `assert!` for each letter of `checks`, in the module of this name.
fn test(module: &str, name: &str, checks: &str) -> String {
    let asserted = checks.chars().map(|check| format!("assert!({check});"));
    let body: String = asserted.collect();
    format!("mod {module} {{ #[test] fn {name}() {{ {name}x(); {body} }} }}\n")
}

fn findings(old: &str, new: &str) -> Vec<String> {
    Repo::changed(&[("src/lib.rs", old)], &[("src/lib.rs", new)]).findings_without_lines()
}

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// The one way in which all three have a place is found whatever they are called and wherever they stand.
#[test]
fn tests_that_became_fewer_are_found_in_any_order() {
    let old = ["xy", "xz", "yw"];
    for order in ORDERS {
        for names in ORDERS.map(|names| names.map(|name| ["a", "b", "c"][name])) {
            let tests = order.map(|index| test(names[index], "t", old[index]));
            for [first, second] in [["xyzv", "xyzw"], ["xyzw", "xyzv"]] {
                let new = test("m", "d", first) + &test("m2", "e", second);
                let found = findings(&tests.concat(), &new);
                assert!(found.is_empty(), "{order:?} {names:?} {first}: {found:?}");
            }
        }
    }
}

/// Another test that is new beside them takes nothing away.
#[test]
fn a_new_test_beside_them_does_not_take_the_place_of_another() {
    let old = [("a", "xy"), ("b", "xz"), ("c", "yw")].map(|(name, checks)| test(name, "t", checks));
    let new = test("m", "d", "xyzw") + &test("m2", "e", "xyzv");
    for beside in ["x", "xy", "q"] {
        let other = test("n", "f", beside);
        let found = [
            findings(&old.concat(), &format!("{new}{other}")),
            findings(&old.concat(), &format!("{other}{new}")),
        ];
        assert!(found.concat().is_empty(), "{beside} {found:?}");
    }
}

/// An assertion that two of them need stands for one only.
#[test]
fn tests_that_need_more_than_there_is_are_reported() {
    let old = ["xy", "xz", "xw"];
    let tests = [("a", 0), ("b", 1), ("c", 2)].map(|(name, index)| test(name, "t", old[index]));
    let new = test("m", "d", "xyzw") + &test("m2", "e", "xyzw");
    assert_eq!(findings(&tests.concat(), &new).len(), 1);
}

/// Two tests with the same body, of which one is ignored, become two others, of which one is.
#[test]
fn of_two_with_the_same_body_the_ignored_one_stays_the_ignored_one() {
    let one = |module: &str, name: &str, attribute: &str| {
        format!("mod {module} {{ {attribute} #[test] fn {name}() {{ assert!(x); }} }}\n")
    };
    let ignored = "#[ignore]";
    for (names, marks) in [
        (["a", "b"], ["", ignored]),
        (["a", "b"], [ignored, ""]),
        (["b", "a"], ["", ignored]),
        (["b", "a"], [ignored, ""]),
    ] {
        let old = one(names[0], "old", marks[0]) + &one(names[1], "old", marks[1]);
        for new in [["", ignored], [ignored, ""]] {
            let new = one("c", "new", new[0]) + &one("d", "new", new[1]);
            assert!(findings(&old, &new).is_empty(), "{old}{new}");
        }
        let both = one("c", "new", ignored) + &one("d", "new", ignored);
        assert_eq!(findings(&old, &both).len(), 1, "{old}");
    }
}

/// Each new one could be each old one by what it asserts.
#[test]
fn of_two_that_assert_the_same_each_stays_with_its_cases() {
    let test = |name: &str, rows: &str| {
        format!("#[test] fn {name}() {{ for y in [{rows}] {{ {name}x(y); assert!(x); }} }}\n")
    };
    let old = [test("a", "1, 2, 3"), test("b", "1, 2")].concat();
    for (first, second) in [("1, 2", "1, 2, 3"), ("1, 2, 3", "1, 2")] {
        let new = [test("c", first), test("d", second)].concat();
        assert_eq!(findings(&old, &new), [""; 0], "{new}");
    }
}
