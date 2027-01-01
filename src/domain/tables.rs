//! The cases a test goes through: the rows of the tables in its body, and its `#[case]` attributes.

use std::collections::BTreeSet;

use contracts::ensures;

use super::finding::{Count, Unit};
use super::function::Table;
use super::matching::matched;
use super::multiset::Multiset;
use super::pairing::Pair;

/// How many cases the shortened tables held and hold (INV-12). A table of which no row is left is
/// not counted: it cannot be told which one it became.
#[ensures(ret.is_none_or(Count::fell))]
#[ensures(ret.is_some() || !before.is_test || after.cases >= before.cases)]
pub(crate) fn fewer(Pair { before, after }: Pair) -> Option<Count> {
    let mut shorter = shortened(&before.tables, &after.tables);
    shorter.push((before.cases, after.cases));
    shorter.retain(|(before, after)| after < before);
    let count = Count {
        unit: Unit::Cases,
        before: shorter.iter().map(|(before, _)| before).sum(),
        after: shorter.iter().map(|(_, after)| after).sum(),
    };
    (before.is_test && count.fell()).then_some(count)
}

/// The sizes of each changed table and of the one it became, which still has some of its rows. Each new one
/// stands for one old one at most. As many as possible have one, and those that share most go first.
fn shortened(before: &[Table], after: &[Table]) -> Vec<(usize, usize)> {
    let (old, new) = (changed(before, after), changed(after, before));
    let of_old = |old: &Multiset<&str>| new.iter().map(|new| old.shared(new)).collect();
    let shared: Vec<Vec<usize>> = old.iter().map(of_old).collect();
    let counts: BTreeSet<_> = shared
        .iter()
        .flatten()
        .filter(|count| **count > 0)
        .collect();
    let counts: Vec<_> = counts.into_iter().rev().collect();
    let became = matched(old.len(), &counts, |count, index| {
        let shared = shared[index].iter().enumerate();
        let enough = shared.filter(|(_, shared)| *shared >= *count);
        enough.map(|(place, _)| place).collect()
    });
    let sizes = became.into_iter();
    sizes
        .map(|(index, place)| (old[index].len(), new[place].len()))
        .collect()
}

/// The rows of each table that does not stand among the others as it is, in an order that does not depend
/// on where they stand (INV-3).
fn changed<'a>(tables: &'a [Table], others: &[Table]) -> Vec<Multiset<&'a str>> {
    let mut changed = without(tables, others);
    changed.sort_unstable();
    changed.into_iter().map(rows).collect()
}

/// The tables without those that stand among the others as they are.
fn without<'a>(tables: &'a [Table], others: &[Table]) -> Vec<&'a Table> {
    let mut others: Vec<_> = others.iter().collect();
    let mut is_among = |table: &Table| {
        let index = others.iter().position(|other| *other == table);
        index.map(|index| others.swap_remove(index)).is_some()
    };
    tables.iter().filter(|table| !is_among(table)).collect()
}

fn rows(table: &Table) -> Multiset<&str> {
    table.iter().map(String::as_str).collect()
}
