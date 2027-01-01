//! How each language writes a test down.

use super::{Dialect, Fate, Stopped, Test};

pub(super) const SETTINGS: &str = "[shell.helpers]\n\"cases/*.sh\" = [\"run\"]\n";

pub(super) const RUST: Dialect = Dialect {
    files: ["crates/a/src/lib.rs", "crates/b/src/lib.rs", "tests/all.rs"],
    plain_file: "plain.rs",
    plain: |name| format!("fn {name}() {{ g(); }}\n"),
    // The last row that is taken out leaves no table to compare.
    fates: |test, fate| !matches!(fate, Fate::WithFewerCases) || test.cases > 1,
    shown: |test| test.name.clone(),
    has_bodies: true,
    code: rust,
};

pub(super) const PYTHON: Dialect = Dialect {
    files: ["test_a.py", "deep/test_b.py", "deep/c_test.py"],
    plain_file: "test_plain.py",
    plain: |name| format!("def {name}():\n    g()\n"),
    fates: |_, fate| {
        let only_in_rust = matches!(
            fate,
            Fate::WithoutAttribute | Fate::WithoutShouldPanic | Fate::WithFewerCases
        );
        !only_in_rust
    },
    shown: |test| format!("test_{}", test.name),
    has_bodies: true,
    code: python,
};

pub(super) const BATS: Dialect = Dialect {
    files: ["a.bats", "deep/b.bats", "deep/c.bats"],
    plain_file: "plain.bats",
    plain: |name| format!("{name}() {{ g; }}\n"),
    fates: |test, fate| match fate {
        // Two of a name in one file differ in their assertions only, so one has to be left.
        Fate::Shortened => test.assertions.len() > 1,
        Fate::Weakened | Fate::LeftEarly => false,
        _ => (PYTHON.fates)(test, fate),
    },
    shown: |test| format!("{}: a 'test' {{", test.name),
    has_bodies: true,
    code: bats,
};

pub(super) const CALLS: Dialect = Dialect {
    files: ["cases/a.sh", "cases/b.sh", "cases/c.sh"],
    plain_file: "cases/plain.sh",
    plain: |name| format!("{name}() {{ g; }}\n"),
    fates: |_, fate| matches!(fate, Fate::Kept | Fate::Moved | Fate::Deleted),
    shown: |test| format!("run {} \"a; b\" $'\\''", test.name),
    has_bodies: false,
    code: call,
};

fn rust(test: &Test, noise: bool) -> String {
    let when = |is_there: bool, text: &'static str| if is_there { text } else { "" };
    let rows =
        (0..test.cases).map(|row| format!("({}, {row}),{}", test.id, when(noise, " // [\n")));
    let assertions = test.assertions.iter().enumerate();
    let assertions =
        assertions.map(|(index, compares)| assertion(test.id, index, *compares, noise));
    [
        // Two of a name in one file stand in modules of their own.
        &format!("mod m{} {{\n", test.id),
        when(noise, "/// #[test] fn in_a_comment() { assert!(x); }\n"),
        when(test.has_attribute, "#[test]\n"),
        when(test.should_panic, "#[should_panic(expected = \"}\")]\n"),
        when(test.stopped == Stopped::ByMark, "#[ignore = \"slow\"]\n"),
        &format!("fn {}() {{\n", test.name),
        when(test.stopped == Stopped::ByReturn, "return;\n"),
        &format!("for x in [{}] {{ g(x); }}\n", rows.collect::<String>()),
        &assertions.collect::<String>(),
        "}\n}\n",
    ]
    .concat()
}

fn assertion(id: usize, index: usize, compares: bool, noise: bool) -> String {
    match (compares, noise) {
        (true, false) => format!("assert_eq!(f({id}, {index}), 1);\n"),
        (true, true) => format!("  assert_eq!(\n f({id},{index}), // why\n 1,\n );\n"),
        (false, _) => format!("assert!(f({id}, {index}));\n"),
    }
}

fn python(test: &Test, noise: bool) -> String {
    let when = |is_there: bool, text: &'static str| if is_there { text } else { "" };
    let assertions = test.assertions.iter().enumerate();
    let assertions = assertions.map(|(index, compares)| {
        let value = format!("f({}, {index})", test.id);
        match (compares, noise) {
            (true, false) => format!("        self.assertEqual({value}, 1)\n"),
            (true, true) => format!("        self.assertEqual(\n {value}, # why\n 1,\n )\n"),
            (false, _) => format!("        assert {value}\n"),
        }
    });
    [
        &format!("class T{}(TestCase):\n", test.id),
        when(
            noise,
            "    TEXT = \"\"\"\ndef test_x():\n    assert x\n\"\"\"\n",
        ),
        when(
            test.stopped == Stopped::ByMark,
            "    @unittest.skip(\"slow\")\n",
        ),
        &format!("    def {}(self):\n", (PYTHON.shown)(test)),
        when(noise, "        # assert x\n"),
        "        pass\n",
        when(test.stopped == Stopped::ByReturn, "        return\n"),
        &assertions.collect::<String>(),
    ]
    .concat()
}

fn bats(test: &Test, noise: bool) -> String {
    let when = |is_there: bool, text: &'static str| if is_there { text } else { "" };
    let assertions = (0..test.assertions.len()).map(|index| {
        let blanks = when(noise, "  \\\n  ");
        format!("  assert_equal {blanks} \"$(f {} {index})\" 1\n", test.id)
    });
    [
        when(
            noise,
            "TEXT='\nassert_x () { x; }'\n# @test \"x\" { }\ncat <<EOF\nassert_x\nEOF\n",
        ),
        &format!("@test \"{}\" {{\n", (BATS.shown)(test)),
        when(test.stopped == Stopped::ByMark, "  skip \"slow\"\n"),
        when(noise, "  # assert_x; skip\n"),
        "  true\n",
        &assertions.collect::<String>(),
        "}\n",
    ]
    .concat()
}

fn call(test: &Test, noise: bool) -> String {
    let call = (CALLS.shown)(test);
    if noise {
        let call = call.replacen(' ', "   \\\n ", 1);
        format!("cat <<EOF\nrun x\nEOF\ntrue && {{ {call} >/dev/null; }}; # run y\n")
    } else {
        format!("{call}; ")
    }
}
