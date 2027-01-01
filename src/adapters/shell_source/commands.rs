//! What the commands of a script say, as far as a function may be called by it.

use brush_parser::ast::{CompoundCommand, RedirectList, SimpleCommand};

use super::own_parts::writes_a_file;
use super::said::Said;

/// Commands whose arguments name no function that is called.
const SAYING: [&str; 5] = ["echo", "printf", "unset", "rm", ":"];
/// How another script is read, which may run the functions it finds.
const SOURCES: [&str; 2] = [".", "source"];

pub(super) fn reads_a_script(words: &[String]) -> bool {
    words
        .first()
        .is_some_and(|name| SOURCES.contains(&name.as_str()))
}

/// What a command says with its arguments. In `"$(a)"` a name can be a call too. `is_read` says whether
/// something else may read what the command writes.
pub(super) fn simple_says(command: &SimpleCommand, words: &[String], is_read: bool) -> Said {
    let text = command.to_string();
    let only_says = words
        .first()
        .is_some_and(|name| SAYING.contains(&name.as_str()));
    // `printf -v name` gives a variable its value.
    let is_kept = words.get(1).is_some_and(|word| word == "-v");
    let may_be_read = is_read || is_kept || writes_a_file(command);
    if only_says && !may_be_read {
        Said::by(run_by(&text))
    } else {
        Said::by(&text)
    }
}

/// What a compound command says beside the commands in it.
pub(super) fn compound_says(command: &CompoundCommand, redirects: Option<&RedirectList>) -> Said {
    let redirects = redirects.map_or_default(ToString::to_string);
    Said::by(&format!("{} {redirects}", head(command)))
}

/// What of a text runs when it is only said: `echo "$(a)"`
fn run_by(text: &str) -> &str {
    let start = text.find("$(").or_else(|| text.find('`'));
    start.map_or("", |start| &text[start..])
}

/// What stands before the commands in it.
fn head(command: &CompoundCommand) -> String {
    match command {
        CompoundCommand::ForClause(each) => {
            let values = each.values.iter().flatten().map(|word| word.value.as_str());
            values.collect::<Vec<_>>().join(" ")
        }
        CompoundCommand::CaseClause(choice) => {
            let patterns = choice.cases.iter().flat_map(|case| &case.patterns);
            let words = patterns
                .chain([&choice.value])
                .map(|word| word.value.as_str());
            words.collect::<Vec<_>>().join(" ")
        }
        CompoundCommand::ExtendedTest(test) => test.to_string(),
        CompoundCommand::Arithmetic(test) => test.to_string(),
        _ => String::new(),
    }
}
