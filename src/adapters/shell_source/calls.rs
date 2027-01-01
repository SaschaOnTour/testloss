//! Which functions of a script run: those to which there is a way from the script, through the
//! functions it calls.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::once;

use super::said::Said;
use crate::domain::function::{Called, Function};

const CUT_OFF: &str = "what calls it is never reached";
const NOT_CALLED: &str = "nothing in the script calls it any more";

/// Where commands stand: in a function, by its place among the found ones, or outside any.
pub(super) type Within = Option<usize>;

/// A command of a script. It can name functions among its arguments too, as `run test_a` does.
pub(super) struct Site {
    pub(super) within: Within,
    pub(super) said: Said,
    pub(super) is_reached: bool,
    /// Whether it is a case itself.
    pub(super) is_case: bool,
    pub(super) reads_a_script: bool,
}

/// Whether each of the functions is called.
pub(super) fn called(sites: &[Site], found: &[Function]) -> Vec<Called> {
    let graph = Graph::of(sites, found);
    let running = graph.running();
    let others = if graph.may_be_read(&running) {
        graph.reachable(running.union(&graph.unnamed).copied().collect())
    } else {
        BTreeSet::new()
    };
    let of_function = |index| {
        if !is_plain(&found[index]) {
            Called::Unknown
        } else if running.contains(&index) {
            Called::Yes
        } else if others.contains(&index) {
            Called::Unknown
        } else if graph.unnamed.contains(&index) {
            Called::No(NOT_CALLED.to_owned())
        } else {
            Called::No(CUT_OFF.to_owned())
        }
    };
    (0..found.len()).map(of_function).collect()
}

/// A function that the script defines in any case, when it gets there.
pub(super) struct Definition {
    /// Its place among the found ones.
    pub(super) index: usize,
    /// How many commands stand before it.
    pub(super) before: usize,
}

/// The functions whose name a later one takes before anything of the script could have called them.
pub(super) fn replaced(
    definitions: &[Definition],
    sites: &[Site],
    found: &[Function],
) -> Vec<usize> {
    let names: BTreeSet<_> = found.iter().map(|one| one.name.as_str()).collect();
    let may_call = |site: &Site| {
        let is_of_script = site.within.is_none() && site.is_reached;
        is_of_script && (site.said.names().any(|name| names.contains(name)) || site.reads_a_script)
    };
    // How many of the commands before each may have called one.
    let calls: Vec<_> = once(0)
        .chain(sites.iter().scan(0, |count, site| {
            *count += usize::from(may_call(site));
            Some(*count)
        }))
        .collect();
    let mut last: BTreeMap<&str, &Definition> = BTreeMap::new();
    let replaced = definitions.iter().filter_map(|definition| {
        let before = last.insert(&found[definition.index].name, definition)?;
        (calls[before.before] == calls[definition.before]).then_some(before.index)
    });
    replaced.collect()
}

/// The functions of a script and the commands that may call them.
struct Graph<'a> {
    sites: &'a [Site],
    found: &'a [Function],
    by_name: BTreeMap<&'a str, Vec<usize>>,
    /// Those that are named nowhere but in themselves.
    unnamed: BTreeSet<usize>,
}

impl<'a> Graph<'a> {
    fn of(sites: &'a [Site], found: &'a [Function]) -> Self {
        let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (index, function) in found.iter().enumerate() {
            by_name.entry(&function.name).or_default().push(index);
        }
        let mut unnamed: BTreeSet<_> = by_name.values().flatten().copied().collect();
        for site in sites {
            let named = site.said.names().filter_map(|name| by_name.get(name));
            for index in named.flatten().filter(|index| site.within != Some(**index)) {
                unnamed.remove(index);
            }
        }
        Self {
            sites,
            found,
            by_name,
            unnamed,
        }
    }

    /// The functions that the script runs, and those that run by themselves with what they call.
    fn running(&self) -> BTreeSet<usize> {
        let found = self.found.iter().enumerate();
        let by_themselves = found.filter(|(_, one)| one.has_test_attribute);
        self.reachable(by_themselves.map(|(index, _)| index).collect())
    }

    /// The functions to which there is a way from the script or from one of `others`.
    fn reachable(&self, others: BTreeSet<usize>) -> BTreeSet<usize> {
        let mut open: Vec<Within> = others.iter().copied().map(Some).chain([None]).collect();
        let mut reachable = others;
        while let Some(within) = open.pop() {
            for index in self.meant_within(within) {
                if reachable.insert(index) {
                    open.push(Some(index));
                }
            }
        }
        reachable
    }

    /// The functions that are named where the script gets to, or that it may look for there.
    fn meant_within(&self, within: Within) -> Vec<usize> {
        let sites = self.sites.iter();
        let sites = sites.filter(|site| site.is_reached && site.within == within);
        let of_site = |site: &'a Site| {
            let names = site.said.names().filter_map(|name| self.by_name.get(name));
            let others = self
                .by_name
                .iter()
                .filter(|(name, _)| site.said.may_find(name));
            names.chain(others.map(|(_, places)| places)).flatten()
        };
        sites.flat_map(of_site).copied().collect()
    }

    /// The commands that are reached if these functions run.
    fn reached(&self, running: &BTreeSet<usize>) -> impl Iterator<Item = &Site> {
        let sites = self.sites.iter().filter(|site| site.is_reached);
        sites.filter(|site| site.within.is_none_or(|index| running.contains(&index)))
    }

    /// Whether somebody else may run the functions nobody names here: `bats` with its `setup`, or a
    /// script that this one reads, as with `. shunit2`, unless it runs tests itself.
    fn may_be_read(&self, running: &BTreeSet<usize>) -> bool {
        let runs_tests = self.reached(running).any(|site| site.is_case)
            || running.iter().any(|index| self.found[*index].is_test);
        let is_of_bats = self.found.iter().any(|one| one.has_test_attribute);
        is_of_bats || !runs_tests && self.reached(running).any(|site| site.reads_a_script)
    }
}

/// Whether it is a function that only runs when it is called: no case, and no test that `bats` runs.
fn is_plain(function: &Function) -> bool {
    function.words.is_empty() && !function.has_test_attribute
}
