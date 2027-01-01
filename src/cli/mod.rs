//! The command line: wires the adapters together and turns the result into an exit code.

#[cfg(test)]
mod tests;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, ValueEnum};

use crate::adapters::git::GitRepository;
use crate::adapters::python_source::PythonReader;
use crate::adapters::report::{json, text};
use crate::adapters::rust_source::{RustReader, Vocabulary};
use crate::adapters::settings::{Both, Settings, SettingsError};
use crate::adapters::shell_source::ShellReader;
use crate::adapters::side_by_side::SideBySide;
use crate::app::check::{Check, CheckError};
use crate::domain::finding::Report;
use crate::domain::language::Language;
use crate::ports::in_use::InUse;
use crate::ports::repository::{Repository, RepositoryError};
use crate::ports::source_reader::Reading;

const FOUND: u8 = 1;
const FAILED: u8 = 2;

/// List the tests and assertions lost between a git revision and the working tree
#[derive(Debug, Parser)]
#[command(version, after_help = "Exit code: 0 no findings, 1 findings, 2 error")]
struct Arguments {
    /// The older revision, as git names it
    #[arg(long, value_name = "REV")]
    base: String,

    /// What to print
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// The configuration file [default: testloss.toml at the top of the repository, if there]
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// A folder of the repository
    #[arg(long, value_name = "DIR", default_value = ".")]
    repo: PathBuf,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// Why the program ends without a report.
#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Check(#[from] CheckError),
    #[error("cannot start the threads that read the files: {0}")]
    Threads(#[from] rayon::ThreadPoolBuildError),
    #[error("cannot write the report as JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("cannot print the report: {0}")]
    Output(#[from] io::Error),
}

/// Runs the program with the arguments of the process.
pub fn run() -> ExitCode {
    let arguments = Arguments::parse();
    // Even a fault of the program itself must not look like findings, or like none (INV-6).
    let outcome = std::panic::catch_unwind(|| report(&arguments));
    exit_code(outcome.unwrap_or(Outcome::Failed))
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    NothingLost,
    Losses,
    Failed,
}

/// Only a report without findings is a success (INV-6).
fn exit_code(outcome: Outcome) -> ExitCode {
    match outcome {
        Outcome::NothingLost => ExitCode::SUCCESS,
        Outcome::Losses => ExitCode::from(FOUND),
        Outcome::Failed => ExitCode::from(FAILED),
    }
}

fn report(arguments: &Arguments) -> Outcome {
    match check(arguments).and_then(|report| print(&report, arguments.format)) {
        Ok(0) => Outcome::NothingLost,
        Ok(_) => Outcome::Losses,
        Err(failure) => {
            eprintln!("testloss: {failure}");
            Outcome::Failed
        }
    }
}

fn check(arguments: &Arguments) -> Result<Report, Failure> {
    let repository = GitRepository::open(&arguments.repo)?;
    let (settings, in_use) = settings(arguments, repository.root())?;
    let reading = SideBySide::new()?;
    compared(&repository, &reading, &settings, &in_use, &arguments.base)
}

/// The configuration that stood in `revision`, if there was one.
fn older(
    repository: &dyn Repository,
    in_use: &InUse,
    revision: &str,
) -> Result<Option<Settings>, Failure> {
    let Some(path) = &in_use.path else {
        return Ok(None);
    };
    let content = repository.file(revision, path)?;
    let older = content.map(|content| Settings::of_revision(revision, path, content));
    Ok(older.transpose()?)
}

/// Compares `revision` with the working tree, in every language.
fn compared(
    repository: &dyn Repository,
    reading: &dyn Reading,
    settings: &Settings,
    in_use: &InUse,
    revision: &str,
) -> Result<Report, Failure> {
    let older = older(repository, in_use, revision)?;
    let settings = Both {
        now: settings,
        before: older.as_ref().unwrap_or(settings),
    };
    let rust = RustReader {
        vocabulary: Vocabulary {
            test_attributes: settings.test_attributes(),
            assertions: settings.assertions(),
        },
    };
    let python = PythonReader {
        assertions: settings.assertions(),
    };
    let shell = ShellReader {
        assertions: settings.assertions(),
        names: &settings,
    };
    let check = Check {
        repository,
        reading,
        readers: &[
            (Language::Rust, &rust),
            (Language::Python, &python),
            (Language::Shell, &shell),
        ],
        run_rules: &[(Language::Rust, &rust), (Language::Python, &python)],
        rules: &settings,
        in_use,
    };
    Ok(check.run(revision)?)
}

fn settings(arguments: &Arguments, root: &Path) -> Result<(Settings, InUse), SettingsError> {
    match &arguments.config {
        Some(file) => Settings::load(file, root),
        None => Settings::load_default(root),
    }
}

/// Prints the report and returns how many findings it holds.
fn print(report: &Report, format: Format) -> Result<usize, Failure> {
    io::stdout().write_all(render(report, format)?.as_bytes())?;
    Ok(report.findings.len())
}

fn render(report: &Report, format: Format) -> Result<String, Failure> {
    Ok(match format {
        Format::Text => text::render(report),
        Format::Json => json::render(report)?,
    })
}
