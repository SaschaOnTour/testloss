//! Parentheses and `case` that stand in each other.

use super::{NONE, edited, refused};

/// Brush takes the `esac )` of most of them for one more pattern.
#[test]
fn a_case_that_ends_before_a_parenthesis_is_read() {
    for source in [
        "(case ä in y) z ;; esac)\n",
        "(case x in y) z ;;\nesac)\n",
        "(case x in a|esac) { z; } ;; y) ;; esac)\n",
        "(case x in y) z ;; (b) (z) ;;& esac); (case x in y) z; ;; esac)\n",
        "( case x in (esac) z ;; (y) echo esac ;; esac )\n",
        "( case x in y) ( case x in y) z ;; esac ) ;; esac ); echo \"$( (case x in (y) z ;; esac) )\"\n",
    ] {
        let source = source.repeat(3) + "run a\n";
        let line = source.lines().count();
        let gone = format!("test_vanished run a a-tests.sh:{line} old 1->0 tests");
        assert_eq!(edited(&source, "true\n"), [gone]);
    }
}

#[test]
fn parentheses_can_stand_sixteen_deep_and_cases_six() {
    let nested = |open: &str, close: &str, depth: usize| {
        open.repeat(depth) + "run a" + &close.repeat(depth) + "\n"
    };
    for (open, close, deepest, column) in [
        ("( ", " )", 16, 33),
        ("case x in y) ", " ;; esac", 6, 86),
        ("case x in (y) ", " ;; esac", 6, 92),
        ("case x in y) ", "; esac", 6, 86),
        ("case x in case) ", "; esac", 6, 104),
        ("( case x in (y) ", " ;; esac )", 6, 106),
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
    assert!(refused("a-tests.sh", "( ".repeat(40)).contains("too deep"));
}

/// As long as it is never closed, the parser would take twice as long for each.
#[test]
fn a_case_is_counted_wherever_a_command_can_begin() {
    for open in [
        "case x in y) echo esac; ",
        "case x\n\nin y) ",
        "case x in\n(a|esac) ;; y) time -p ",
        "function f case x in y) ",
        "f () { case x in y) ",
        "coproc f { case x in y) ",
        "coproc case x in y) ",
        "for case do case x in y) ",
        "for x do case x in y) ",
        "x=(a) >f; [[ a ]] && case x in y) ! ",
        "a <<E | case x in y) \nE\nE\n",
    ] {
        let said = refused("a-tests.sh", open.repeat(7));
        assert!(said.contains("too deep"), "{open}: {said}");
    }
}

/// Where a command cannot begin, `case` and `esac` are words like any other.
#[test]
fn only_a_command_opens_a_case() {
    for line in [
        "echo then case x in",
        "x=(case x in\ncase x in)",
        "[[ x && case == x || ( case == in ) ]]",
        "case case\nin\ncase) a ;;\nesac",
        "a >case case x in",
        "for case in a esac; do :; done",
        "function case { :; }\nfunction esac { :; }",
        "(( case = 1, case ))",
    ] {
        let source = format!("{line}\n").repeat(20) + "run a\n";
        assert_eq!(edited(&source, "true\n").len(), 1, "{line}");
    }
}

#[test]
fn a_mistake_behind_an_ended_case_is_reported_where_it_stands() {
    let before = "(case x in y) z ;; esac); (case x in y) ;; esac); ";
    for (mistake, place) in [("echo \"$(if)\"", 6), (";; x", 1)] {
        let said = refused("a-tests.sh", format!("{before}{mistake}\n"));
        let column = before.len() + place;
        assert!(said.contains(&format!("a-tests.sh:1:{column}: ")), "{said}");
    }
}
