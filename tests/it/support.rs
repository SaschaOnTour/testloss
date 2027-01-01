//! A throwaway git repository and the program run in it.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

use crate::lines::findings_and_renames;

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
        let run = self.run(&["--base", "HEAD", "--format", "json"]);
        assert_ne!(run.code, 2, "{}", run.stderr);
        let (findings, _) = findings_and_renames(&run.stdout);
        assert_eq!(run.code, i32::from(!findings.is_empty()));
        findings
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
