//! The cases a test goes through: the rows of the tables in its body, and its `#[case]` attributes.

use contracts::ensures;

use super::finding::{Count, Unit};
use super::function::Table;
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

/// The sizes of each changed table and of the one it became. Each new one stands for one old one
/// at most.
fn shortened(before: &[Table], after: &[Table]) -> Vec<(usize, usize)> {
    let mut new: Vec<_> = without(after, before).into_iter().map(rows).collect();
    let mut sizes = Vec::new();
    for old in without(before, after).into_iter().map(rows) {
        let shared = new.iter().map(|table| old.shared(table)).enumerate();
        let best = shared.max_by_key(|(_, shared)| *shared);
        if let Some((index, _)) = best.filter(|(_, shared)| *shared > 0) {
            sizes.push((old.len(), new.swap_remove(index).len()));
        }
    }
    sizes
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
