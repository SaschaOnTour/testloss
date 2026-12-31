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
        let mut is_used = vec![false; self.list.len()];
        for path in paths {
            for index in self.set.matches(path) {
                is_used[index] = true;
            }
        }
        let patterns = self.list.iter().zip(is_used);
        patterns
            .filter(|(_, is_used)| !is_used)
            .map(|(pattern, _)| pattern.clone())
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
