//! Server-side storage logic independent of the host and wire format.
#![forbid(unsafe_code)]

pub mod index;
pub mod planner;

/// A caller-interned, exact item variant. Keep the mapping stable across pages.
pub type Key = u32;
pub const MAX_SLOTS: usize = 512;

#[derive(Debug)]
pub struct Quote {
    pub plan: planner::Plan,
    pub sources: Vec<(Key, index::SlotId, u64)>,
}

#[derive(Debug)]
pub enum PreviewError {
    NeedsRescan,
    Selection(index::IndexError),
    Planning(planner::PlanError),
}

/// Quote from a consistent view. This does not reserve stock or authorize execution.
pub fn preview(
    index: &index::Index,
    catalog: &planner::Catalog,
    key: Key,
    amount: u64,
) -> Result<Quote, PreviewError> {
    if !index.is_valid() {
        return Err(PreviewError::NeedsRescan);
    }
    let plan = catalog
        .plan(key, amount, |k| index.free(k))
        .map_err(PreviewError::Planning)?;
    let mut sources = Vec::new();
    for &(k, count) in &plan.withdrawals {
        let picks = index
            .select_up_to(k, count, MAX_SLOTS - sources.len())
            .map_err(PreviewError::Selection)?;
        sources.extend(picks.into_iter().map(|(slot, n)| (k, slot, n)));
    }
    Ok(Quote { plan, sources })
}
