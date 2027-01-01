//! Where the configuration stands.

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

/// The path within `root`, by the folders the file really stands in. The file itself can be a link, which
/// took the place of another file or stood there before.
fn path_in(root: &Path, file: &Path) -> Option<String> {
    // A name alone has no folder that could be looked up.
    let file = Path::new(".").join(file);
    let folder = file.parent()?.canonicalize().ok()?;
    let folder = folder
        .strip_prefix(root.canonicalize().ok()?)
        .ok()?
        .to_owned();
    folder.join(file.file_name()?).to_str().map(str::to_owned)
}

fn shown(file: &Path) -> String {
    file.display().to_string()
}
