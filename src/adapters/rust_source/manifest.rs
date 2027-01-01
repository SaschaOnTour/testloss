//! Which files `cargo test` begins at, as `Cargo.toml` and cargo's own rules say it.

use std::iter::once;

use serde::Deserialize;

use super::files::joined;
use super::parse::{behind, text};
use crate::domain::files::File;
use crate::domain::function::{Ignored, LeftOut};
use crate::ports::source_reader::Unreadable;

pub(super) const NAME: &str = "Cargo.toml";

/// What of the file matters here.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Entries {
    package: Option<About>,
    lib: Option<Entry>,
    bin: Vec<Entry>,
    test: Vec<Entry>,
    example: Vec<Entry>,
    bench: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct About {
    name: String,
    autolib: Option<bool>,
    autobins: Option<bool>,
    autotests: Option<bool>,
    autoexamples: Option<bool>,
    autobenches: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    name: Option<String>,
    path: Option<String>,
    test: Option<bool>,
    #[serde(default, rename = "required-features")]
    required_features: Vec<String>,
}

/// What a crate is built as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Library,
    Program,
    Test,
    Example,
    Bench,
}

/// A crate that the manifest names.
#[derive(Debug)]
struct Target {
    kind: Kind,
    name: String,
    /// Where its file may stand, seen from the top of the repository.
    places: Vec<String>,
    /// Whether the manifest says so itself.
    has_path: bool,
    left_out: LeftOut,
}

/// A package and its folder.
#[derive(Debug)]
pub(super) struct Package {
    file: String,
    /// With its slash, and empty at the top of the repository.
    folder: String,
    about: About,
    targets: Vec<Target>,
}

impl Package {
    /// The package the file describes, if it is not only that of a workspace.
    pub(super) fn read(file: &File) -> Result<Option<Self>, Unreadable> {
        let mut entries: Entries = toml::from_str(text(file)?).map_err(|e| {
            let start = e.span().unwrap_or_default().start;
            behind(file, start, e.message())
        })?;
        let folder = file.path.strip_suffix(NAME).unwrap_or_default();
        Ok(entries.package.take().map(|about| Self {
            file: file.path.clone(),
            folder: folder.to_owned(),
            targets: targets(entries, folder, &about.name),
            about,
        }))
    }

    /// Whether a crate begins at the file, and if so, whether its tests are left out. Any package may
    /// name the file, and otherwise the nearest one owns it. One crate that runs is enough.
    pub(super) fn root(packages: &[Self], path: &str) -> Option<LeftOut> {
        let named = packages.iter().filter_map(|package| package.named(path));
        let around = packages.iter().filter(|p| path.starts_with(&p.folder));
        let owner = around.max_by_key(|package| package.folder.len());
        let usual = owner.and_then(|owner| owner.usual(path));
        let best = named.chain(usual).min_by_key(|left_out| left_out.ignored);
        // Nothing says what becomes of a file outside any package.
        best.or_else(|| owner.is_none().then(LeftOut::default))
    }

    /// The same for a file that the manifest names.
    fn named(&self, path: &str) -> Option<LeftOut> {
        let at_file = |target: &&Target| target.places.iter().any(|place| place == path);
        let targets = self.targets.iter().filter(at_file);
        let left_out = targets.map(|target| target.left_out.clone());
        let best = left_out.min_by_key(|left_out| left_out.ignored)?;
        Some(LeftOut {
            because: format!("{} {}", self.file, best.because),
            ..best
        })
    }

    /// The same for a file that cargo looks for by itself, unless the manifest names it.
    fn usual(&self, path: &str) -> Option<LeftOut> {
        let within = path.strip_prefix(&self.folder)?;
        let (kind, name) = usual_crate(within, &self.about.name)?;
        let (is_found, key) = self.about.finds(kind);
        let is_same = |target: &Target| target.kind == kind && target.name == name;
        let is_elsewhere = |target: &Target| target.has_path && is_same(target);
        if self.named(path).is_some() {
            None
        } else if !is_found {
            Some(self.says(&format!("sets {key} = false and does not name this file")))
        } else if self.targets.iter().any(is_elsewhere) {
            Some(self.says("names another file for this target"))
        } else {
            Some(LeftOut::default())
        }
    }

    fn says(&self, what: &str) -> LeftOut {
        LeftOut::always(format!("{} {what}", self.file))
    }
}

impl About {
    /// Whether cargo looks for crates of this kind by itself, and the key that says so.
    fn finds(&self, kind: Kind) -> (bool, &'static str) {
        let (found, key) = match kind {
            Kind::Library => (self.autolib, "autolib"),
            Kind::Program => (self.autobins, "autobins"),
            Kind::Test => (self.autotests, "autotests"),
            Kind::Example => (self.autoexamples, "autoexamples"),
            Kind::Bench => (self.autobenches, "autobenches"),
        };
        (found.unwrap_or(true), key)
    }
}

/// The folders in which cargo looks for one crate in each file and each folder.
const FOLDERS: [(&str, Kind); 4] = [
    ("src/bin/", Kind::Program),
    ("tests/", Kind::Test),
    ("examples/", Kind::Example),
    ("benches/", Kind::Bench),
];

/// The kind and the name of the crate that cargo itself finds in the file, if it does.
fn usual_crate<'a>(path: &'a str, package: &'a str) -> Option<(Kind, &'a str)> {
    match path {
        "src/lib.rs" => Some((Kind::Library, "")),
        "src/main.rs" => Some((Kind::Program, package)),
        _ => FOLDERS.iter().find_map(|(folder, kind)| {
            let file = path.strip_prefix(folder)?;
            let name = file
                .strip_suffix("/main.rs")
                .or_else(|| file.strip_suffix(".rs"));
            let name = name.filter(|name| !name.contains('/'))?;
            Some((*kind, name))
        }),
    }
}

/// The crates that the manifest of the package in `folder` names.
fn targets(entries: Entries, folder: &str, package: &str) -> Vec<Target> {
    let library = entries.lib.into_iter().map(|entry| Entry {
        // Its name is that of the crate and says nothing about the file.
        name: None,
        ..entry
    });
    let library = library.map(|entry| (Kind::Library, entry));
    let entries = library
        .chain(entries.bin.into_iter().map(|entry| (Kind::Program, entry)))
        .chain(entries.test.into_iter().map(|entry| (Kind::Test, entry)))
        .chain(
            entries
                .example
                .into_iter()
                .map(|entry| (Kind::Example, entry)),
        )
        .chain(entries.bench.into_iter().map(|entry| (Kind::Bench, entry)));
    let targets = entries.map(|(kind, entry)| target(kind, entry, folder, package));
    targets.collect()
}

fn target(kind: Kind, entry: Entry, folder: &str, package: &str) -> Target {
    let left_out = left_out(&entry);
    let name = entry.name.unwrap_or_default();
    let places = match &entry.path {
        Some(path) => vec![path.clone()],
        None => usual_places(kind, &name, package),
    };
    let places = places.iter().map(|place| joined(folder, place));
    Target {
        kind,
        places: places.collect(),
        has_path: entry.path.is_some(),
        left_out,
        name,
    }
}

/// How far the manifest leaves the tests of a crate out.
fn left_out(entry: &Entry) -> LeftOut {
    if entry.test == Some(false) {
        LeftOut::always("sets test = false for this target")
    } else if entry.required_features.is_empty() {
        LeftOut::default()
    } else {
        LeftOut {
            ignored: Ignored::Sometimes,
            because: "sets required-features for this target".to_owned(),
        }
    }
}

/// Where the file of a crate can stand if the manifest does not say it. Cargo takes the one that is there.
fn usual_places(kind: Kind, name: &str, package: &str) -> Vec<String> {
    let folder = FOLDERS.iter().find(|(_, of)| *of == kind);
    match folder {
        None => vec!["src/lib.rs".to_owned()],
        Some((folder, _)) => {
            let place = |ending: &str| format!("{folder}{name}{ending}");
            let is_main = kind == Kind::Program && name == package;
            let main = is_main.then(|| "src/main.rs".to_owned());
            let places = main.into_iter().chain(once(place(".rs")));
            places.chain(once(place("/main.rs"))).collect()
        }
    }
}
