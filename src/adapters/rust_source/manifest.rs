//! Which files `cargo test` begins at, as `Cargo.toml` and cargo's own rules say it.

use std::collections::BTreeMap;
use std::iter::once;

use serde::Deserialize;

use super::parse::{behind, text};
use crate::domain::files::File;
use crate::domain::function::LeftOut;

use crate::ports::source_reader::Unreadable;

pub(super) const NAME: &str = "Cargo.toml";

/// What of the file matters here.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Entries {
    package: Option<About>,
    lib: Option<Target>,
    bin: Vec<Target>,
    test: Vec<Target>,
    example: Vec<Target>,
    bench: Vec<Target>,
}

#[derive(Debug, Deserialize)]
struct About {
    name: String,
    autotests: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct Target {
    name: Option<String>,
    path: Option<String>,
    test: Option<bool>,
}

/// A package and its folder.
#[derive(Debug)]
pub(super) struct Package {
    file: String,
    /// With its slash, and empty at the top of the repository.
    folder: String,
    finds_tests: bool,
    /// The files that the manifest names, and whether their tests run.
    targets: BTreeMap<String, bool>,
}

impl Package {
    /// The package the file describes, if it is not only that of a workspace.
    pub(super) fn read(file: &File) -> Result<Option<Self>, Unreadable> {
        let entries: Entries = toml::from_str(text(file)?).map_err(|e| {
            let start = e.span().unwrap_or_default().start;
            behind(file, start, e.message())
        })?;
        let targets = targets(&entries);
        Ok(entries.package.map(|about| Self {
            file: file.path.clone(),
            folder: file.path.strip_suffix(NAME).unwrap_or_default().to_owned(),
            finds_tests: about.autotests.unwrap_or(true),
            targets,
        }))
    }

    /// The path of a file of this package, seen from its folder. The nearest package owns a file.
    pub(super) fn owner<'p>(packages: &'p [Self], path: &str) -> Option<&'p Self> {
        let around = packages.iter().filter(|p| path.starts_with(&p.folder));
        around.max_by_key(|package| package.folder.len())
    }

    /// Whether a crate begins at the file, and if so, whether its tests are left out.
    pub(super) fn root(&self, path: &str) -> Option<LeftOut> {
        let path = path.strip_prefix(&self.folder)?;
        let is_run = self.targets.get(path).copied();
        let is_found = |folder| folder != TESTS || self.finds_tests;
        match (is_run, usual_root(path).map(is_found)) {
            (Some(true), _) | (None, Some(true)) => Some(LeftOut::default()),
            (Some(false), _) => Some(self.says("test = false for this target")),
            (None, Some(false)) => Some(self.says("autotests = false and does not name this file")),
            (None, None) => None,
        }
    }

    fn says(&self, what: &str) -> LeftOut {
        LeftOut::always(format!("{} sets {what}", self.file))
    }
}

const TESTS: &str = "tests";

/// The folder of the package in which cargo itself looks for this file, if it does.
fn usual_root(path: &str) -> Option<&str> {
    let (folder, rest) = path.split_once('/')?;
    let is_crate = |rest: &str| match rest.split_once('/') {
        Some((_, name)) => name == "main.rs",
        None => true,
    };
    let is_root = match (folder, rest.strip_prefix("bin/")) {
        ("src", Some(program)) => is_crate(program),
        ("src", None) => matches!(rest, "lib.rs" | "main.rs"),
        (TESTS | "examples" | "benches", _) => is_crate(rest),
        _ => false,
    };
    is_root.then_some(folder)
}

fn targets(entries: &Entries) -> BTreeMap<String, bool> {
    let package = entries.package.as_ref().map(|about| about.name.as_str());
    let named = |targets: &[Target], folder: &str| -> Vec<_> {
        let targets = targets.iter();
        targets
            .flat_map(|target| {
                let paths = paths(target, folder, package);
                paths.into_iter().map(|path| (path, target.is_run()))
            })
            .collect()
    };
    let library = entries.lib.iter().map(|target| {
        let path = target.path.as_deref().unwrap_or("src/lib.rs");
        (path.to_owned(), target.is_run())
    });
    library
        .chain(named(&entries.bin, "src/bin"))
        .chain(named(&entries.test, TESTS))
        .chain(named(&entries.example, "examples"))
        .chain(named(&entries.bench, "benches"))
        .collect()
}

impl Target {
    fn is_run(&self) -> bool {
        self.test.unwrap_or(true)
    }
}

/// Where the file of the target may stand.
fn paths(target: &Target, folder: &str, package: Option<&str>) -> Vec<String> {
    let name = target.name.as_deref().unwrap_or_default();
    let is_main = folder == "src/bin" && package == Some(name);
    match &target.path {
        Some(path) => vec![path.clone()],
        None if is_main => vec!["src/main.rs".to_owned()],
        None => {
            let base = format!("{folder}/{name}");
            let file = once(format!("{base}.rs"));
            file.chain(once(format!("{base}/main.rs"))).collect()
        }
    }
}
