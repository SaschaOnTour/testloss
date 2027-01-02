//! Parentheses and `case` that stand in each other.

use super::{NONE, edited, refused};

/// Brush takes the `esac )` for one more pattern.
#[test]
fn a_case_that_ends_before_a_parenthesis_is_read() {
    for source in [
        "(case ä in y) z ;; esac)\n",
        "( case x in (esac) z ;; (y) echo esac ;; esac )\n",
        "( case x in y) ( case x in y) z ;; esac ) ;; esac ); echo \"$( (case x in (y) z ;; esac) )\"\n",
    ] {
        let source = source.repeat(3) + "run a\n";
        assert_eq!(
            edited(&source, "true\n"),
            ["test_vanished run a a-tests.sh:4 old 1->0 tests"]
        );
    }
}

#[test]
fn parentheses_can_stand_sixteen_deep_and_cases_six() {
    let nested = |open: &str, close: &str, depth: usize| {
        open.repeat(depth) + "run a" + &close.repeat(depth) + "\n"
    };
    for (open, close, deepest, column) in [
        ("( ", " )", 16, 33),
        ("case x in y) ", " ;; esac", 6, 79),
        ("case x in (y) ", " ;; esac", 6, 85),
        ("case x in y) ", "; esac", 6, 79),
        ("case x in case) ", "; esac", 6, 97),
        ("( case x in (y) ", " ;; esac )", 6, 99),
    ] {
        let beside = nested(open, close, 1).repeat(deepest) + &"echo case x in\n".repeat(deepest);
        let fine = nested(open, close, deepest) + "\n" + &beside;
        assert_eq!(edited(&fine, &fine), NONE);
        assert_eq!(edited(&fine, "true\n").len(), deepest + 1);
        let said = refused("a-tests.sh", nested(open, close, deepest + 1));
        let wanted = format!("a-tests.sh:1:{column}: parentheses or `case` stand too deep");
        assert!(said.contains(&wanted), "{said}");
    }
    assert!(refused("a-tests.sh", "( a; ".repeat(17)).contains("too deep"));
    // Never closed, and still an answer.
    for open in ["( ", "case x in y) echo esac; ", "case x\n\nin y) "] {
        assert!(refused("a-tests.sh", open.repeat(40)).contains("too deep"));
    }
}
