//! The configuration together with that of the older revision.
//!
//! A name or a pattern that a change takes out of the file, or a file that it newly excludes, would take
//! the losses of the same change out of sight. So what either of the two names counts, and only what both
//! exclude is left out.

use std::collections::{BTreeMap, BTreeSet};

use super::patterns::Patterns;
use super::{Settings, has_extension};
use crate::domain::language::Language;
use crate::ports::path_rules::{Call, HelperNames, Loosened, PathRules, Tree, Unused};

/// Both configurations, used for both trees. Where the older revision had none, both are the one there is.
#[derive(Clone, Copy)]
pub(crate) struct Both<'a> {
    pub(crate) now: &'a Settings,
    pub(crate) before: &'a Settings,
}

impl Both<'_> {
    /// Attributes that make a function a test, beside the known ones.
    pub(crate) fn test_attributes(self) -> Vec<String> {
        either(&self.now.test_attributes, &self.before.test_attributes)
    }

    /// Macros and functions that assert, beside the known ones.
    pub(crate) fn assertions(self) -> Vec<String> {
        either(&self.now.assertions, &self.before.assertions)
    }

    /// The patterns that only the older one has, with the files that are compared for these alone.
    fn dropped_patterns(&self, paths: &[&str]) -> Vec<Loosened> {
        let Settings {
            test_data,
            python,
            shell,
            helpers,
            ..
        } = self.before;
        let now = self.now;
        let only = |is_known: &dyn Fn(&str) -> bool| -> Vec<&str> {
            let paths = paths.iter().copied();
            paths.filter(|path| !is_known(path)).collect()
        };
        let data = only(&|path| now.test_data.matches(path));
        let sources = only(&|path| now.language(path) == self.before.language(path));
        let of_sources = [python, shell].into_iter();
        let of_sources = of_sources.chain(helpers.iter().map(|one| &one.files));
        let of_sources = of_sources.flat_map(|patterns| matching(patterns, &sources));
        let all = matching(test_data, &data).into_iter().chain(of_sources);
        all.map(|(pattern, files)| Loosened::Pattern { pattern, files })
            .collect()
    }

    /// The helpers that only the older one names for files in which they are called.
    fn dropped_helpers(&self, calls: &[Call]) -> impl Iterator<Item = Loosened> {
        let mut helpers: BTreeMap<&str, usize> = BTreeMap::new();
        for (file, name) in calls {
            if !self.now.helpers_in(file).any(|one| one == *name) {
                *helpers.entry(name).or_default() += 1;
            }
        }
        let helpers = helpers.into_iter();
        helpers.map(|(name, files)| Loosened::Helper {
            name: name.to_owned(),
            files,
        })
    }

    /// The patterns that only the new one excludes, with the files that are compared all the same.
    fn newly_excluded(&self, paths: &[&str]) -> Vec<Loosened> {
        let patterns = matching(&self.now.excluded, paths).into_iter();
        patterns
            .map(|(pattern, files)| Loosened::Excluded { pattern, files })
            .collect()
    }
}

impl PathRules for Both<'_> {
    /// By the configuration of its own tree, and where that says nothing by the other one.
    fn language(&self, tree: Tree, path: &str) -> Option<Language> {
        let (own, other) = match tree {
            Tree::Before => (self.before, self.now),
            Tree::After => (self.now, self.before),
        };
        let either = own.language(path).or_else(|| other.language(path));
        either.filter(|_| !self.is_excluded(path))
    }

    fn is_excluded(&self, path: &str) -> bool {
        self.is_newly_excluded(path) && self.before.excluded.matches(path)
    }

    fn is_newly_excluded(&self, path: &str) -> bool {
        self.now.excluded.matches(path)
    }

    fn is_snapshot(&self, path: &str) -> bool {
        has_extension(path, "snap") && !self.is_excluded(path)
    }

    fn is_test_data(&self, path: &str) -> bool {
        let is_named = self.now.test_data.matches(path) || self.before.test_data.matches(path);
        is_named && !self.is_excluded(path)
    }

    fn unused(&self, paths: &[String], calls: &[Call]) -> Vec<Unused> {
        self.now.unused(paths, calls)
    }

    fn loosened(&self, paths: &[&str], calls: &[Call]) -> Vec<Loosened> {
        let (now, before) = (self.now, self.before);
        let attributes = only_in(&before.test_attributes, &now.test_attributes);
        let assertions = only_in(&before.assertions, &now.assertions);
        let names = attributes.chain(assertions);
        names
            .map(|name| Loosened::Name(name.clone()))
            .chain(self.dropped_patterns(paths))
            .chain(self.dropped_helpers(calls))
            .chain(self.newly_excluded(paths))
            .collect()
    }
}

impl HelperNames for Both<'_> {
    fn helpers(&self, path: &str) -> Vec<&str> {
        let helpers = self.now.helpers_in(path);
        let helpers = helpers.chain(self.before.helpers_in(path));
        helpers.collect::<BTreeSet<_>>().into_iter().collect()
    }
}

fn either(now: &[String], before: &[String]) -> Vec<String> {
    now.iter().chain(only_in(before, now)).cloned().collect()
}

fn only_in<'a>(names: &'a [String], others: &[String]) -> impl Iterator<Item = &'a String> {
    names.iter().filter(|name| !others.contains(name))
}

/// The patterns that match some of the paths, each with how many.
fn matching(patterns: &Patterns, paths: &[&str]) -> Vec<(String, usize)> {
    let counted = patterns.counted(paths.iter().copied());
    let matching = counted.filter(|(_, files)| *files > 0);
    matching
        .map(|(pattern, files)| (pattern.clone(), files))
        .collect()
}
