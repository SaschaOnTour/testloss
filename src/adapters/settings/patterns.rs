//! Patterns of paths, written as in `.gitignore`.

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

/// Some patterns, and what they match.
#[derive(Debug, Default)]
pub(super) struct Patterns {
    pub(super) list: Vec<String>,
    set: GlobSet,
}

impl Patterns {
    pub(super) fn new(list: Vec<String>) -> Result<Self, globset::Error> {
        let mut set = GlobSetBuilder::new();
        for pattern in &list {
            // `*` stays within a folder and `**` does not.
            let glob = GlobBuilder::new(&anywhere(pattern))
                .literal_separator(true)
                .build()?;
            set.add(glob);
        }
        Ok(Self {
            set: set.build()?,
            list,
        })
    }

    pub(super) fn matches(&self, path: &str) -> bool {
        self.set.is_match(path)
    }

    /// The patterns that match none of the paths.
    pub(super) fn unused(&self, paths: &[String]) -> impl Iterator<Item = String> {
        let counted = self.counted(paths.iter().map(String::as_str));
        let unused = counted.filter(|(_, files)| *files == 0);
        unused.map(|(pattern, _)| pattern.clone())
    }

    /// Each pattern and how many of the paths it matches.
    pub(super) fn counted<'p>(
        &self,
        paths: impl Iterator<Item = &'p str>,
    ) -> impl Iterator<Item = (&String, usize)> {
        let mut files = vec![0; self.list.len()];
        for index in paths.flat_map(|path| self.set.matches(path)) {
            files[index] += 1;
        }
        self.list.iter().zip(files)
    }
}

/// A pattern without a slash fits in every folder.
fn anywhere(pattern: &str) -> String {
    if pattern.contains('/') {
        pattern.to_owned()
    } else {
        format!("**/{pattern}")
    }
}
