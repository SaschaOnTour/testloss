//! Commands within `$(…)`: `bash -n` reads them, so a wrong one makes the script unreadable.

use super::super::support::Repo;

fn code(script: &str) -> i32 {
    let repo = Repo::new(&[("a-test.sh", script)]);
    repo.run().code
}

#[test]
fn a_script_with_wrong_commands_in_a_substitution_is_an_error() {
    for script in [
        "echo $(if)",
        "echo $(x |)",
        "x=$(echo 'case '; if)",
        "echo $(echo case; if)",
        "echo \"$(echo case; if)\"",
        "echo \"$(if; case x in a) echo b ;; esac)\"",
        "echo \"$(case x in (a) if ;; b) c ;; esac)\"",
        "echo \"$(case; x)\"",
        "x=$(A=<(y); if)",
        "echo $(x=<(if))",
        "echo $(echo $(x=<(if)))",
        "echo $(x=<(y=<(if)))",
        "x=$(A=<(y) z; echo $(if))",
        "x=$(if; A=<(y) z)",
        "x=$(A=<(y) z; cat <(if))",
        "x=$(A=<(y) z; B=; (if))",
        "x=$(A=<(y) z; (B=<w; if))",
        "x=$(echo '=<('; if)",
        "x=$(cat <)",
        "x=$(A=< (y))",
        "x=$(A=>(if))",
        "x=$(y= |)",
        "x=$(if)",
        "echo \"a $(if) b\"",
        "echo $(echo $(if))",
        "echo $(echo \"$(if)\")",
        "echo ${x:-$(if)}",
        "echo \"${x:-$(if)}\"",
        "x=$(( 1 + $(if) ))",
        "[[ $(if) ]]",
        "diff <(if) x",
        "for x in $(if); do y; done",
        "cat <<< $(if)",
        "cat <<A > $(if)\ntext\nA",
        "cat <<A\ntext\nA\necho $(if)",
    ] {
        assert_eq!(code(script), 2, "{script}");
    }
}

#[test]
fn what_bash_reads_only_when_it_runs_is_no_error() {
    for script in [
        "echo $(ls | wc)",
        "echo $()",
        "x=$(echo '=<(')",
        "echo $(echo $(echo \"$(x)\"))",
        "echo '$(if)' \"\\$(if)\"",
        "echo `if`",
        "cat <<A\n$(if)\nA",
        "cat <<-A\n$(if)\nA",
        "cat <<A <<'B'\n$(if)\nA\n$(if)\nB",
        "# $(if)",
        // What the parser alone would take for an error.
        "x=$(A=<(printf y) z \"$b/c\") || y \"${x:0:200}\"",
        "echo \"next: $(case $x in a) echo b ;; *) echo c ;; esac).\"",
        "echo \"$(if y; then case $x in a | b) echo b ;; esac; fi)\"",
        "echo \"$(case $x in (a) case y in b) z ;; esac ;; esac)\"",
        "x=$(A=<(y $(z); (w)) B=<(y) z)",
        "x=$(A=>(y) z)",
        "x=$(echo ä; A=<(ö) B=<(ü) z) || y \"${x:0:200}\"",
    ] {
        assert_eq!(code(script), 0, "{script}");
    }
}

#[test]
fn a_wrong_command_is_reported_where_its_word_stands() {
    let script = "true\n  echo a \"$(if)\"\n";
    let repo = Repo::new(&[("a-test.sh", script)]);
    let said = repo.run().stderr;
    assert!(said.contains("a-test.sh:2:10: the shell syntax"), "{said}");
}

#[test]
fn commands_that_stand_too_deep_in_each_other_are_an_error() {
    let nested = |depth: usize| format!("echo {}x{}", "$(echo ".repeat(depth), ")".repeat(depth));
    assert_eq!(code(&nested(16)), 0);
    let repo = Repo::new(&[("a-test.sh", &nested(17))]);
    let run = repo.run();
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("too deep in each other"),
        "{}",
        run.stderr
    );
    assert_eq!(code(&nested(2_000)), 2);
    let cases = |depth: usize| {
        let (open, close) = ("case x in (y) ", " ;; esac");
        format!("echo $({}x{})", open.repeat(depth), close.repeat(depth))
    };
    assert_eq!([6, 7].map(|depth| code(&cases(depth))), [0, 2]);
    // A value that is a process counts as one more.
    let value = |depth: usize| {
        nested(depth)
            .replacen("$(echo ", "$(A=<(echo ", 1)
            .replacen(')', "))", 1)
    };
    assert_eq!(code(&value(15)), 0);
    assert_eq!(code(&value(16)), 2);
    // One among the arguments does not: the parser reads it with them.
    assert_eq!(code(&nested(16).replace('x', "<(x)")), 0);
}
