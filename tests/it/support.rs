//! A throwaway git repository and the program run in it.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

/// A list of files: path and content.
pub(crate) type Files<'a> = &'a [(&'a str, &'a str)];

/// A git repository in a temporary folder.
pub(crate) struct Repo {
    dir: TempDir,
}

/// What one run of the program left.
pub(crate) struct Run {
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl Repo {
    /// A repository whose only commit holds `files`.
    pub(crate) fn new(files: Files) -> Self {
        let repo = Self {
            dir: TempDir::new().unwrap(),
        };
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        for (path, content) in files {
            repo.write(path, content);
        }
        repo.commit();
        repo
    }

    /// A repository at `before`, with `after` as its uncommitted working tree.
    pub(crate) fn changed(before: Files, after: Files) -> Self {
        let repo = Self::new(before);
        for (path, _) in before {
            repo.remove(path);
        }
        for (path, content) in after {
            repo.write(path, content);
        }
        repo
    }

    pub(crate) fn path(&self) -> &Path {
        self.dir.path()
    }

    pub(crate) fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let path = self.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    pub(crate) fn remove(&self, path: &str) {
        fs::remove_file(self.path().join(path)).unwrap();
    }

    pub(crate) fn commit(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message=state"]);
    }

    pub(crate) fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(self.path())
            .envs([
                ("GIT_CONFIG_GLOBAL", "/dev/null"),
                ("GIT_CONFIG_SYSTEM", "/dev/null"),
            ])
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs the program in the repository.
    pub(crate) fn run(&self, args: &[&str]) -> Run {
        let output = self.command().args(args).output().unwrap();
        Run::from(output)
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_testloss"));
        command.current_dir(self.path());
        command
    }

    /// The findings against `HEAD`, one line each.
    pub(crate) fn findings(&self) -> Vec<String> {
        self.findings_and_renames().0
    }

    /// The findings and the renames against `HEAD`, one line each.
    pub(crate) fn findings_and_renames(&self) -> (Vec<String>, Vec<String>) {
        let run = self.run(&["--base", "HEAD", "--format", "json"]);
        let findings = run.lines("findings", finding);
        let code = i32::from(!findings.is_empty());
        assert_eq!(run.code, code, "exit code; stderr: {}", run.stderr);
        let renames = run.lines("renamed", |r| {
            format!("{} -> {}", at(&r["from"]), at(&r["to"]))
        });
        (findings, renames)
    }

    /// The findings against `HEAD` without the lines they stand in.
    pub(crate) fn findings_without_lines(&self) -> Vec<String> {
        let findings = self.findings().into_iter();
        findings.map(|finding| without_line(&finding)).collect()
    }

    /// The renames against `HEAD`, one line each.
    pub(crate) fn renames(&self) -> Vec<String> {
        self.findings_and_renames().1
    }
}

impl Run {
    fn lines(&self, list: &str, line: impl Fn(&Value) -> String) -> Vec<String> {
        let report: Value = serde_json::from_str(&self.stdout)
            .unwrap_or_else(|e| panic!("no JSON ({e}); stderr: {}", self.stderr));
        report[list].as_array().unwrap().iter().map(line).collect()
    }
}

impl From<Output> for Run {
    fn from(output: Output) -> Self {
        Self {
            code: output.status.code().unwrap(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

/// Cuts the number out of `file:line`.
pub(crate) fn without_line(finding: &str) -> String {
    let words = finding.split(' ').map(|word| match word.rsplit_once(':') {
        Some((file, line)) if line.parse::<usize>().is_ok() => file,
        _ => word,
    });
    words.collect::<Vec<_>>().join(" ")
}

fn at(place: &Value) -> String {
    let name = place["name"].as_str().unwrap();
    let file = place["file"].as_str().unwrap();
    format!("{name} {file}:{}", place["line"])
}

/// `kind name file:line revision before->after unit`, without what a finding does not have.
fn finding(finding: &Value) -> String {
    let text = |key: &str| finding[key].as_str().map(str::to_owned);
    let line = finding["line"]
        .as_u64()
        .map_or(String::new(), |l| format!(":{l}"));
    let count = &finding["count"];
    let count = count["unit"]
        .as_str()
        .map(|unit| format!("{}->{} {unit}", count["before"], count["after"]));
    [
        text("kind"),
        text("name"),
        text("file").map(|file| file + &line),
        text("revision"),
        count,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}
