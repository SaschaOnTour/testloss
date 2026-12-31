//! Which names make a test, which assert, and what an assertion says.

use ruff_python_ast::{BoolOp, CmpOp, Expr, ExprCall};

use crate::domain::function::Says;

const TEST_PREFIX: &str = "test";
const ASSERTION_PREFIX: &str = "assert";

/// The methods of `unittest` that say what a value is, or which error comes.
const NAME_A_VALUE: [&str; 15] = [
    "assertEqual",
    "assertEquals",
    "assertIs",
    "assertIsNone",
    "assertAlmostEqual",
    "assertCountEqual",
    "assertMultiLineEqual",
    "assertSequenceEqual",
    "assertListEqual",
    "assertTupleEqual",
    "assertSetEqual",
    "assertDictEqual",
    "assertRaises",
    "assertRaisesRegex",
    "assertWarns",
];

/// The methods of `unittest` that leave more than one value standing.
const NAME_A_CONDITION: [&str; 17] = [
    "assertTrue",
    "assertFalse",
    "assertNotEqual",
    "assertNotAlmostEqual",
    "assertIsNot",
    "assertIsNotNone",
    "assertIn",
    "assertNotIn",
    "assertIsInstance",
    "assertNotIsInstance",
    "assertGreater",
    "assertGreaterEqual",
    "assertLess",
    "assertLessEqual",
    "assertRegex",
    "assertNotRegex",
    "assertLogs",
];

pub(super) fn is_test(name: &str) -> bool {
    name.starts_with(TEST_PREFIX)
}

/// The known names and those the project adds.
#[derive(Clone, Copy)]
pub(super) struct Vocabulary<'a> {
    pub(super) assertions: &'a [String],
}

impl Vocabulary<'_> {
    pub(super) fn is_assertion(self, name: &str) -> bool {
        name.starts_with(ASSERTION_PREFIX) || self.assertions.iter().any(|a| a == name)
    }
}

/// The last name of `a.b.c`, or of what a call calls.
pub(super) fn last_name(expression: &Expr) -> Option<&str> {
    match expression {
        Expr::Name(name) => Some(&name.id),
        Expr::Attribute(attribute) => Some(&attribute.attr.id),
        _ => None,
    }
}

/// What the call of the assertion `name` says. `assertEqual(x, True)` says no more than
/// `assertTrue(x)`.
pub(super) fn call_says(name: &str, call: &ExprCall) -> Says {
    if NAME_A_VALUE.contains(&name)
        && !call
            .arguments
            .args
            .iter()
            .any(Expr::is_boolean_literal_expr)
    {
        Says::WhatAValueIs
    } else if NAME_A_VALUE.contains(&name) || NAME_A_CONDITION.contains(&name) {
        Says::ThatAConditionHolds
    } else {
        Says::WhatAHelperChecks
    }
}

/// What an `assert` statement says: `a == b` and `a is b` name a value, everything else holds for
/// more than one.
pub(super) fn statement_says(test: &Expr) -> Says {
    let names_a_value = match test {
        Expr::Compare(compare) => {
            let names = |op: &CmpOp| matches!(op, CmpOp::Eq | CmpOp::Is);
            let holds_bool = compare.operands.iter().any(Expr::is_boolean_literal_expr);
            compare.ops.iter().all(names) && !holds_bool
        }
        Expr::BoolOp(all) if all.op == BoolOp::And => {
            let mut parts = all.values.iter();
            parts.any(|part| statement_says(part) == Says::WhatAValueIs)
        }
        _ => false,
    };
    if names_a_value {
        Says::WhatAValueIs
    } else {
        Says::ThatAConditionHolds
    }
}
