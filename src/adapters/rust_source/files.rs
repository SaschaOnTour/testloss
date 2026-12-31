//! Where the file of a `mod name;` or an `include!` stands.

use std::iter::once;

/// The places for the module `name` that `file` declares within `modules`. A `path` is one that an
/// attribute names.
pub(super) fn of_module(
    file: &str,
    modules: &[String],
    name: &str,
    path: Option<&str>,
) -> Vec<String> {
    let (folder, stem) = split(file);
    let inner: String = modules.iter().flat_map(|module| [module, "/"]).collect();
    // Which of the two folders it is depends on whether the file is the root of its crate.
    let folders = [
        format!("{folder}{stem}/{inner}"),
        format!("{folder}{inner}"),
    ];
    let named = path.into_iter().flat_map(|path| {
        let beside = modules.is_empty().then(|| format!("{folder}{path}"));
        let within = folders.iter().map(move |folder| format!("{folder}{path}"));
        beside.into_iter().chain(within)
    });
    let usual = folders.iter().flat_map(|folder| {
        let base = format!("{folder}{name}");
        once(format!("{base}.rs")).chain(once(format!("{base}/mod.rs")))
    });
    named.chain(usual).map(|path| resolved(&path)).collect()
}

/// The file at `path`, seen from the folder of `file`.
pub(super) fn beside(file: &str, path: &str) -> String {
    resolved(&format!("{}{path}", split(file).0))
}

/// The folder with its slash, and the name without its ending.
fn split(file: &str) -> (&str, &str) {
    let (folder, name) = file.split_at(file.rfind('/').map_or(0, |slash| slash + 1));
    (folder, name.strip_suffix(".rs").unwrap_or(name))
}

/// The path without `.` and `..`.
fn resolved(path: &str) -> String {
    let mut folders = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                folders.pop();
            }
            part => folders.push(part),
        }
    }
    folders.join("/")
}
