//! One component's authoritative slot observations. The caller interns exact
//! stack variants and serializes observations with inventory changes.
use super::Key;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Unbounded};

/// All faces of the same physical slot must use the same identifier.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SlotId {
    pub inventory: u64,
    pub generation: u64,
    pub slot: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slot {
    pub key: Key,
    pub count: u64,
    pub minimum: u64,
    pub reserved: u64,
    /// Smaller priorities are selected first.
    pub priority: i32,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Totals {
    pub count: u64,
    pub reserved: u64,
    pub protected: u64,
    pub free: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexError {
    Conflict,
    UnknownSlot,
    Reserved,
    Overflow,
    RescanRequired,
    ZeroAmount,
    InsufficientStock,
    SlotLimit,
}

impl Slot {
    fn contribution(self) -> Result<Totals, IndexError> {
        let remaining = self
            .count
            .checked_sub(self.reserved)
            .ok_or(IndexError::Reserved)?;
        let protected = remaining.min(self.minimum);
        Ok(Totals {
            count: self.count,
            reserved: self.reserved,
            protected,
            free: remaining - protected,
        })
    }
}

impl Totals {
    fn replace(self, old: Self, new: Self) -> Result<Self, IndexError> {
        let change = |total: u64, before, after| {
            total
                .checked_sub(before)
                .and_then(|n| n.checked_add(after))
                .ok_or(IndexError::Overflow)
        };
        Ok(Self {
            count: change(self.count, old.count, new.count)?,
            reserved: change(self.reserved, old.reserved, new.reserved)?,
            protected: change(self.protected, old.protected, new.protected)?,
            free: change(self.free, old.free, new.free)?,
        })
    }
}

#[derive(Default)]
struct Stock {
    totals: Totals,
    contributors: BTreeSet<SlotId>,
    available: BTreeMap<(i32, SlotId), u64>,
}

/// Empty slots retain their revision and configured minimum in the reverse map.
/// On a revision gap freeze the view and replace it with a fresh, complete scan.
#[derive(Default)]
pub struct Index {
    slots: BTreeMap<SlotId, Slot>,
    items: BTreeMap<Key, Stock>,
    revision: u64,
    invalid: bool,
}

impl Index {
    pub fn is_valid(&self) -> bool {
        !self.invalid
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A second shelf may expose an existing slot only with an identical observation.
    pub fn attach(&mut self, id: SlotId, slot: Slot) -> Result<bool, IndexError> {
        if self.slots.get(&id).is_some_and(|seen| *seen != slot) {
            return Err(IndexError::Conflict);
        }
        self.update(id, slot)
    }

    /// Accept an initial snapshot or a contiguous authoritative revision.
    /// Returns false for a replay. Conflicting observations never change totals.
    pub fn update(&mut self, id: SlotId, slot: Slot) -> Result<bool, IndexError> {
        if self.invalid {
            return Err(IndexError::RescanRequired);
        }
        if let Some(old) = self.slots.get(&id) {
            if slot.revision < old.revision || slot == *old {
                return Ok(false);
            }
            if slot.revision == old.revision {
                return Err(IndexError::Conflict);
            }
            if slot.revision - old.revision != 1 {
                self.invalid = true;
                return Err(IndexError::RescanRequired);
            }
            if slot.key != old.key && old.reserved != 0 {
                return Err(IndexError::Reserved);
            }
        } else {
            // An inventory cannot have two live generations in a component.
            let first = SlotId {
                inventory: id.inventory,
                generation: 0,
                slot: 0,
            };
            if let Some((other, _)) = self.slots.range(first..).next()
                && other.inventory == id.inventory
                && other.generation != id.generation
            {
                return Err(IndexError::Conflict);
            }
        }
        let added = slot.contribution()?;
        let replaced = match self.slots.get(&id) {
            Some(old) if old.key == slot.key => old.contribution()?,
            _ => Totals::default(),
        };
        // Check the destination before removing anything, including a variant change.
        let totals = self.totals(slot.key).replace(replaced, added)?;
        self.remove_observation(id)?;
        if slot.count != 0 {
            let stock = self.items.entry(slot.key).or_default();
            stock.totals = totals;
            stock.contributors.insert(id);
            if added.free > 0 {
                stock.available.insert((slot.priority, id), added.free);
            }
        }
        self.slots.insert(id, slot);
        Ok(true)
    }

    /// Call only after the last exposure of the physical slot has gone away.
    pub fn detach(&mut self, id: SlotId) -> Result<(), IndexError> {
        if self.invalid {
            return Err(IndexError::RescanRequired);
        }
        if self.slots.get(&id).ok_or(IndexError::UnknownSlot)?.reserved != 0 {
            return Err(IndexError::Reserved);
        }
        self.remove_observation(id)
    }

    fn remove_observation(&mut self, id: SlotId) -> Result<(), IndexError> {
        let next = self.revision.checked_add(1).ok_or(IndexError::Overflow)?;
        if let Some(old) = self.slots.get(&id) {
            if old.count > 0 {
                let stock = self
                    .items
                    .get_mut(&old.key)
                    .expect("nonempty slot has stock");
                stock.totals = stock
                    .totals
                    .replace(old.contribution()?, Totals::default())?;
                stock.available.remove(&(old.priority, id));
                stock.contributors.remove(&id);
                if stock.contributors.is_empty() {
                    self.items.remove(&old.key);
                }
            }
            self.slots.remove(&id);
        }
        self.revision = next;
        Ok(())
    }

    /// The caller checks manual access and commits this change with the inventory.
    pub fn withdraw_manual(&mut self, id: SlotId, amount: u64) -> Result<(), IndexError> {
        if self.invalid {
            return Err(IndexError::RescanRequired);
        }
        if amount == 0 {
            return Err(IndexError::ZeroAmount);
        }
        let mut slot = *self.slots.get(&id).ok_or(IndexError::UnknownSlot)?;
        slot.count = slot
            .count
            .checked_sub(amount)
            .ok_or(IndexError::InsufficientStock)?;
        slot.revision = slot.revision.checked_add(1).ok_or(IndexError::Overflow)?;
        self.update(id, slot)?;
        Ok(())
    }

    /// Invalid views expose no stock. Check is_valid before quoting a plan.
    pub fn totals(&self, key: Key) -> Totals {
        if self.invalid {
            return Totals::default();
        }
        self.items.get(&key).map(|s| s.totals).unwrap_or_default()
    }

    pub fn free(&self, key: Key) -> u64 {
        self.totals(key).free
    }

    /// Seek past the last returned key even if that item has since disappeared.
    pub fn page(&self, after: Option<Key>, limit: usize) -> Vec<(Key, Totals)> {
        if self.invalid {
            return Vec::new();
        }
        self.items
            .range((after.map_or(Unbounded, Excluded), Unbounded))
            .take(limit)
            .map(|(&key, stock)| (key, stock.totals))
            .collect()
    }

    /// Preview only. Use the crate's preview function for a multi-key budget.
    pub fn select(&self, key: Key, amount: u64) -> Result<Vec<(SlotId, u64)>, IndexError> {
        self.select_up_to(key, amount, super::MAX_SLOTS)
    }

    pub(crate) fn select_up_to(
        &self,
        key: Key,
        amount: u64,
        budget: usize,
    ) -> Result<Vec<(SlotId, u64)>, IndexError> {
        if self.invalid {
            return Err(IndexError::RescanRequired);
        }
        if amount == 0 {
            return Err(IndexError::ZeroAmount);
        }
        let stock = self.items.get(&key).ok_or(IndexError::InsufficientStock)?;
        if stock.totals.free < amount {
            return Err(IndexError::InsufficientStock);
        }
        let mut left = amount;
        let mut picks = Vec::new();
        for (&(_, id), &free) in &stock.available {
            if picks.len() == budget {
                return Err(IndexError::SlotLimit);
            }
            let take = free.min(left);
            picks.push((id, take));
            left -= take;
            if left == 0 {
                return Ok(picks);
            }
        }
        Err(IndexError::InsufficientStock)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(slot: u32) -> SlotId {
        SlotId {
            inventory: 5,
            generation: 1,
            slot,
        }
    }

    fn stock(key: Key, count: u64) -> Slot {
        Slot {
            key,
            count,
            minimum: 0,
            reserved: 0,
            priority: 0,
            revision: 1,
        }
    }

    #[test]
    fn duplicate_faces_share_a_slot_and_cannot_override_policy() {
        let mut ix = Index::default();
        let slot = stock(1, 7);
        assert_eq!(ix.attach(id(0), slot), Ok(true));
        assert_eq!(ix.attach(id(0), slot), Ok(false));
        assert_eq!(
            ix.attach(
                id(0),
                Slot {
                    minimum: 2,
                    revision: 2,
                    ..slot
                }
            ),
            Err(IndexError::Conflict)
        );
        let replacement = SlotId {
            generation: 2,
            ..id(0)
        };
        assert_eq!(ix.attach(replacement, slot), Err(IndexError::Conflict));
        assert_eq!(ix.free(1), 7);
        ix.detach(id(0)).unwrap();
        ix.attach(replacement, slot).unwrap();
        assert_eq!(ix.withdraw_manual(id(0), 1), Err(IndexError::UnknownSlot));
        assert_eq!(ix.free(1), 7);
    }

    #[test]
    fn manual_use_preserves_reservations_and_future_minimum() {
        let mut ix = Index::default();
        let slot = Slot {
            minimum: 4,
            reserved: 6,
            ..stock(2, 10)
        };
        ix.update(id(0), slot).unwrap();
        ix.withdraw_manual(id(0), 1).unwrap();
        assert_eq!(
            ix.totals(2),
            Totals {
                count: 9,
                protected: 3,
                reserved: 6,
                free: 0
            }
        );
        assert_eq!(ix.withdraw_manual(id(0), 4), Err(IndexError::Reserved));
        assert_eq!(ix.detach(id(0)), Err(IndexError::Reserved));
        assert_eq!(
            ix.update(
                id(0),
                Slot {
                    revision: 3,
                    ..stock(3, 5)
                }
            ),
            Err(IndexError::Reserved)
        );
        assert_eq!(ix.revision(), 2);
        ix.update(
            id(0),
            Slot {
                revision: 3,
                count: 13,
                ..slot
            },
        )
        .unwrap();
        assert_eq!(
            ix.totals(2),
            Totals {
                count: 13,
                protected: 4,
                reserved: 6,
                free: 3
            }
        );
    }

    #[test]
    fn stale_replays_do_not_resurrect_empty_slots_and_gaps_freeze_the_view() {
        let mut ix = Index::default();
        ix.update(id(0), stock(1, 2)).unwrap();
        ix.update(
            id(0),
            Slot {
                revision: 2,
                ..stock(1, 0)
            },
        )
        .unwrap();
        assert_eq!(ix.update(id(0), stock(1, 2)), Ok(false));
        assert!(ix.page(None, 1).is_empty());
        ix.update(id(1), stock(2, 4)).unwrap();
        assert_eq!(
            ix.update(
                id(0),
                Slot {
                    revision: 4,
                    ..stock(1, 1)
                }
            ),
            Err(IndexError::RescanRequired)
        );
        assert!(!ix.is_valid());
        assert_eq!(ix.free(2), 0);
        assert!(ix.page(None, 1).is_empty());
        assert_eq!(ix.select(2, 1), Err(IndexError::RescanRequired));
    }

    #[test]
    fn variant_change_is_atomic_even_at_the_count_limit() {
        let mut ix = Index::default();
        ix.update(id(0), stock(1, u64::MAX)).unwrap();
        ix.update(id(1), stock(2, 1)).unwrap();
        assert_eq!(
            ix.update(
                id(1),
                Slot {
                    revision: 2,
                    ..stock(1, 1)
                }
            ),
            Err(IndexError::Overflow)
        );
        assert_eq!(ix.revision(), 2);
        assert_eq!(ix.select(2, 1), Ok(vec![(id(1), 1)]));
        ix.update(
            id(0),
            Slot {
                revision: 2,
                ..stock(1, u64::MAX - 1)
            },
        )
        .unwrap();
        ix.update(
            id(1),
            Slot {
                revision: 2,
                ..stock(1, 1)
            },
        )
        .unwrap();
        assert_eq!(ix.free(1), u64::MAX);
        assert_eq!(ix.free(2), 0);
        assert_eq!(ix.page(None, 2).len(), 1);
    }

    #[test]
    fn page_cursor_survives_removal_and_insertion_behind_it() {
        let mut ix = Index::default();
        for key in [4, 2, Key::MAX] {
            ix.update(id(key), stock(key, 1)).unwrap();
        }
        let after = ix.page(None, 1)[0].0;
        assert_eq!(after, 2);
        ix.detach(id(after)).unwrap();
        ix.update(id(1), stock(1, 1)).unwrap();
        let keys: Vec<_> = ix
            .page(Some(after), 2)
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(keys, [4, Key::MAX]);
        assert!(ix.page(Some(Key::MAX), 1).is_empty());
        assert_eq!(ix.page(None, 1)[0].0, 1);
    }

    #[test]
    fn picks_use_priority_then_id_and_skip_unavailable_slots() {
        let mut ix = Index::default();
        ix.update(
            id(0),
            Slot {
                reserved: 2,
                ..stock(1, 2)
            },
        )
        .unwrap();
        ix.update(
            id(3),
            Slot {
                priority: -1,
                ..stock(1, 2)
            },
        )
        .unwrap();
        ix.update(id(2), stock(1, 2)).unwrap();
        ix.update(
            id(1),
            Slot {
                minimum: 1,
                ..stock(1, 2)
            },
        )
        .unwrap();
        assert_eq!(
            ix.select(1, 4),
            Ok(vec![(id(3), 2), (id(1), 1), (id(2), 1)])
        );
        assert_eq!(ix.select(1, 6), Err(IndexError::InsufficientStock));
        assert_eq!(ix.free(1), 5);
    }

    #[test]
    fn source_budget_rejects_the_first_excess_slot() {
        let mut ix = Index::default();
        for n in 0..513 {
            ix.update(id(n), stock(1, 1)).unwrap();
        }
        assert_eq!(ix.select(1, 512).unwrap().len(), 512);
        assert_eq!(ix.select(1, 513), Err(IndexError::SlotLimit));
    }
}
