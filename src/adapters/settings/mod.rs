//! The project's configuration file.

mod both;
mod origin;
mod patterns;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(crate) use both::Both;
use patterns::Patterns;
use serde::Deserialize;

use crate::domain::language::Language;
use crate::ports::in_use::InUse;
use crate::ports::path_rules::{Call, Unused};

/// The file read when none is named.
pub(crate) const DEFAULT_FILE: &str = "testloss.toml";

/// The names of files that hold tests in shell.
const SHELL_ENDINGS: [&str; 5] = [".bats", "-test.sh", "-tests.sh", "_test.sh", "_tests.sh"];

/// What stands in the file. An unknown key is an error, or a typing mistake would switch off a check.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Entries {
    exclude: Vec<String>,
    test_data: Vec<String>,
    test_attributes: Vec<String>,
    assertions: Vec<String>,
    python: PythonEntries,
    shell: ShellEntries,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PythonEntries {
    files: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ShellEntries {
    files: Vec<String>,
    /// The helpers whose calls are tests, for each pattern of files.
    helpers: BTreeMap<String, Vec<String>>,
}

/// Why the configuration cannot be used.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SettingsError {
    #[error("cannot read {}: {cause}", .file.display())]
    Unreadable {
        file: PathBuf,
        cause: std::io::Error,
    },
    #[error("{}: {cause}", .file.display())]
    Invalid {
        file: PathBuf,
        cause: Box<toml::de::Error>,
    },
    #[error("{}: {cause}", .file.display())]
    Pattern {
        file: PathBuf,
        cause: globset::Error,
    },
}

/// The helpers whose calls are tests in the files of one pattern.
#[derive(Debug)]
struct Helpers {
    files: Patterns,
    names: Vec<String>,
}

impl Helpers {
    /// The names that none of the calls in these files has.
    fn unused(&self, calls: &[Call]) -> impl Iterator<Item = Unused> {
        let calls = calls.iter().filter(|(file, _)| self.files.matches(file));
        let called: BTreeSet<_> = calls.map(|(_, helper)| *helper).collect();
        let names = self.names.iter();
        let names = names.filter(move |name| !called.contains(name.as_str()));
        names.map(|name| Unused::Helper {
            name: name.clone(),
            pattern: self.files.list.join(", "),
        })
    }
}

/// The configuration, ready to use.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    excluded: Patterns,
    test_data: Patterns,
    python: Patterns,
    shell: Patterns,
    helpers: Vec<Helpers>,
    /// Attributes that make a function a test, beside the known ones.
    test_attributes: Vec<String>,
    /// Macros and functions that assert, beside the known ones.
    assertions: Vec<String>,
}

impl Settings {
    /// The configuration in `file`, for the repository at `root`.
    pub(crate) fn load(file: &Path, root: &Path) -> Result<(Self, InUse), SettingsError> {
        let text = fs::read_to_string(file).map_err(|cause| SettingsError::Unreadable {
            file: file.to_owned(),
            cause,
        })?;
        let settings = Self::parse(file, &text)?;
        Ok((settings, origin::in_use(file, root, Some(&text))))
    }

    /// The configuration in the project's own file, or the defaults if it has none.
    pub(crate) fn load_default(root: &Path) -> Result<(Self, InUse), SettingsError> {
        let file = root.join(DEFAULT_FILE);
        match Self::load(&file, root) {
            // A link that leads nowhere is there, and was meant to say something.
            Err(SettingsError::Unreadable { cause, .. })
                if cause.kind() == ErrorKind::NotFound && file.symlink_metadata().is_err() =>
            {
                Ok((Self::default(), origin::in_use(&file, root, None)))
            }
            loaded => loaded,
        }
    }

    /// The configuration that stood at `path` in the older `revision`.
    pub(crate) fn of_revision(
        revision: &str,
        path: &str,
        content: Vec<u8>,
    ) -> Result<Self, SettingsError> {
        let file = PathBuf::from(format!("{path} in {revision}"));
        match String::from_utf8(content) {
            Ok(text) => Self::parse(&file, &text),
            Err(cause) => Err(SettingsError::Unreadable {
                file,
                cause: std::io::Error::new(ErrorKind::InvalidData, cause),
            }),
        }
    }

    fn of(entries: Entries) -> Result<Self, globset::Error> {
        let helpers = entries.shell.helpers.into_iter();
        let helpers = helpers.map(|(pattern, names)| {
            Ok(Helpers {
                files: Patterns::new(vec![pattern])?,
                names,
            })
        });
        Ok(Self {
            excluded: Patterns::new(entries.exclude)?,
            test_data: Patterns::new(entries.test_data)?,
            python: Patterns::new(entries.python.files)?,
            shell: Patterns::new(entries.shell.files)?,
            helpers: helpers.collect::<Result<_, globset::Error>>()?,
            test_attributes: entries.test_attributes,
            assertions: entries.assertions,
        })
    }

    fn is_python(&self, path: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        let is_known = name
            .strip_suffix(".py")
            .is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"));
        is_known || self.python.matches(path)
    }

    fn is_shell(&self, path: &str) -> bool {
        SHELL_ENDINGS.iter().any(|ending| path.ends_with(ending))
            || self.shell.matches(path)
            || self
                .helpers
                .iter()
                .any(|helpers| helpers.files.matches(path))
    }

    /// The language of a file whose functions are to be compared, whether it is excluded or not.
    fn language(&self, path: &str) -> Option<Language> {
        if has_extension(path, "rs") {
            Some(Language::Rust)
        } else if self.is_python(path) {
            Some(Language::Python)
        } else {
            self.is_shell(path).then_some(Language::Shell)
        }
    }

    /// The helpers whose calls are tests in this file.
    fn helpers_in(&self, path: &str) -> impl Iterator<Item = &str> {
        let here = self.helpers.iter().filter(|h| h.files.matches(path));
        here.flat_map(|h| &h.names).map(String::as_str)
    }

    /// Every pattern of the configuration.
    fn patterns(&self) -> impl Iterator<Item = &Patterns> {
        let lists = [&self.excluded, &self.test_data, &self.python, &self.shell];
        lists
            .into_iter()
            .chain(self.helpers.iter().map(|helpers| &helpers.files))
    }

    /// What is named in vain, given all paths and all calls of helpers in both trees.
    fn unused(&self, paths: &[String], calls: &[Call]) -> Vec<Unused> {
        let patterns = self.patterns().flat_map(|patterns| patterns.unused(paths));
        let helpers = self.helpers.iter();
        let helpers = helpers.flat_map(|helpers| helpers.unused(calls));
        patterns.map(Unused::Pattern).chain(helpers).collect()
    }

    /// The configuration that `text` is; `file` is only named in an error.
    pub(crate) fn parse(file: &Path, text: &str) -> Result<Self, SettingsError> {
        let entries: Entries = toml::from_str(text).map_err(|cause| SettingsError::Invalid {
            file: file.to_owned(),
            cause: Box::new(cause),
        })?;
        Self::of(entries).map_err(|cause| SettingsError::Pattern {
            file: file.to_owned(),
            cause,
        })
    }
}

fn has_extension(path: &str, extension: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == extension)
}
