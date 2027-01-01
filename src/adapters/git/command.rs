//! The one place that starts a program, and `git` is the only one (INV-10).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

use crate::ports::repository::RepositoryError;

/// `git`, run in one directory.
#[derive(Debug)]
pub(super) struct Git {
    directory: PathBuf,
}

impl Git {
    pub(super) fn in_directory(directory: &Path) -> Self {
        Self {
            directory: directory.to_owned(),
        }
    }

    /// What the command prints, as one line of text.
    pub(super) fn line(&self, args: &[&str]) -> Result<String, RepositoryError> {
        let output = self.output(args)?;
        let text = String::from_utf8(output)
            .map_err(|e| failed(args, &format!("its answer is no UTF-8: {e}")))?;
        Ok(text.trim_end_matches('\n').to_owned())
    }

    /// What the command prints.
    pub(super) fn output(&self, args: &[&str]) -> Result<Vec<u8>, RepositoryError> {
        let output = self.command(args).stdin(Stdio::null()).output();
        checked(args, output)
    }

    /// What the command prints, if it has nothing to complain of. Git only warns of a folder it cannot
    /// look into and leaves out what stands there.
    pub(super) fn full_output(&self, args: &[&str]) -> Result<Vec<u8>, RepositoryError> {
        let output = self.command(args).stdin(Stdio::null()).output();
        let complaint = output.as_ref().ok().and_then(complaint);
        let output = checked(args, output)?;
        complaint.map_or(Ok(output), |said| Err(failed(args, &said)))
    }

    /// What the command prints when it is given `input`.
    pub(super) fn answer(&self, args: &[&str], input: &str) -> Result<Vec<u8>, RepositoryError> {
        let output = self.command(args).spawn().and_then(|mut child| {
            let stdin = child.stdin.take();
            // Written beside the reading, since both pipes are smaller than a repository.
            thread::scope(|scope| {
                let writer =
                    scope.spawn(|| stdin.map_or(Ok(()), |mut to| to.write_all(input.as_bytes())));
                let output = child.wait_with_output();
                // A git that stops early says why itself; its message goes before the broken pipe.
                let written = writer.join().unwrap_or(Ok(()));
                output.and_then(|output| match written {
                    Err(e) if output.status.success() => Err(e),
                    _ => Ok(output),
                })
            })
        });
        checked(args, output)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .current_dir(&self.directory)
            // Reading must neither rewrite the index nor fetch what a partial clone left out.
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("LC_ALL", "C")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }
}

/// The first line git warns with. Other lines are no complaint, such as those of `GIT_TRACE`.
fn complaint(output: &Output) -> Option<String> {
    let said = String::from_utf8_lossy(&output.stderr);
    let mut lines = said.lines();
    let complaint = lines.find(|line| line.starts_with("warning: ") || line.starts_with("error: "));
    complaint.map(str::to_owned)
}

fn checked(args: &[&str], output: std::io::Result<Output>) -> Result<Vec<u8>, RepositoryError> {
    let output = output.map_err(|e| failed(args, &format!("cannot run git: {e}")))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(failed(args, said.trim()))
}

fn failed(args: &[&str], cause: &str) -> RepositoryError {
    RepositoryError(format!("git {}: {cause}", args.join(" ")))
}
