//! Where the configuration stands.

use std::fs;
use std::path::Path;

use crate::ports::in_use::InUse;

/// The file and what was read from it, or nothing if it is not there.
pub(super) fn in_use(file: &Path, root: &Path, text: Option<&str>) -> InUse {
    InUse {
        file: shown(file.strip_prefix(root).unwrap_or(file)),
        path: path_in(root, file),
        content: text.map(|text| text.as_bytes().to_vec()),
    }
}

/// The path within `root`, by the folders the file really stands in. A link has none: git keeps only
/// where it leads.
fn path_in(root: &Path, file: &Path) -> Option<String> {
    let is_link = fs::symlink_metadata(file).is_ok_and(|found| found.is_symlink());
    // A name alone has no folder that could be looked up.
    let file = Path::new(".").join(file);
    let folder = file.parent()?.canonicalize().ok().filter(|_| !is_link)?;
    let folder = folder
        .strip_prefix(root.canonicalize().ok()?)
        .ok()?
        .to_owned();
    folder.join(file.file_name()?).to_str().map(str::to_owned)
}

fn shown(file: &Path) -> String {
    file.display().to_string()
}
