//! Read-only previews. A caller must supply free counts from one consistent snapshot.
use crate::Key;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

pub const MAX_UNITS: u64 = 4096;
pub const MAX_KEYS: usize = 256;
pub const MAX_EDGES: usize = 1024;
pub const MAX_BATCHES: u64 = 4096;

#[derive(Debug)]
pub struct Recipe {
    pub output: Key,
    pub amount: u64,
    pub inputs: Vec<(Key, u64)>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Shortage {
    pub key: Key,
    pub missing: u64,
    /// Empty for a missing recipe, otherwise up to nine consecutive keys of a
    /// cycle in the disabled component. Long cycles need not close in the excerpt.
    pub cycle: Vec<Key>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidRecipe(Key),
    DuplicateRecipe(Key),
    InvalidAmount,
    KeyLimit,
    EdgeLimit,
    BatchLimit,
    Overflow,
    Shortages(Vec<Shortage>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub output: Key,
    pub batches: u64,
    pub surplus: u64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Quantities of existing stock to take, including any finished items.
    pub withdrawals: Vec<(Key, u64)>,
    /// Inputs precede their consumers. The caller still has to reserve space.
    pub steps: Vec<Step>,
}

#[derive(Debug)]
pub struct Catalog {
    recipes: HashMap<Key, Recipe>,
    rank: HashMap<Key, usize>,
    cycles: HashMap<Key, Vec<Key>>,
}

impl Catalog {
    /// Validate one active recipe per output. Disable only recipes on cycles.
    pub fn new(recipes: Vec<Recipe>) -> Result<Self, PlanError> {
        let mut active = HashMap::new();
        let mut roots = Vec::new();
        let mut parents: HashMap<Key, Vec<Key>> = HashMap::new();
        for mut recipe in recipes {
            let key = recipe.output;
            if recipe.amount == 0 || recipe.inputs.is_empty() {
                return Err(PlanError::InvalidRecipe(key));
            }
            let mut merged: Vec<(Key, u64)> = Vec::new();
            let mut positions = HashMap::new();
            for (input, units) in recipe.inputs {
                if units == 0 {
                    return Err(PlanError::InvalidRecipe(key));
                }
                let index = *positions.entry(input).or_insert_with(|| {
                    parents.entry(input).or_default().push(key);
                    merged.push((input, 0));
                    merged.len() - 1
                });
                merged[index].1 = merged[index]
                    .1
                    .checked_add(units)
                    .ok_or(PlanError::Overflow)?;
            }
            recipe.inputs = merged;
            if active.insert(key, recipe).is_some() {
                return Err(PlanError::DuplicateRecipe(key));
            }
            roots.push(key);
        }

        // Kosaraju's first pass. Explicit exit markers avoid recursion on long chains.
        let mut seen = HashSet::new();
        let mut finished = Vec::new();
        let mut stack = Vec::new();
        for root in roots {
            stack.push((root, false));
            while let Some((key, exiting)) = stack.pop() {
                if exiting {
                    finished.push(key);
                } else if seen.insert(key) {
                    stack.push((key, true));
                    if let Some(recipe) = active.get(&key) {
                        stack.extend(recipe.inputs.iter().map(|&(input, _)| (input, false)));
                    }
                }
            }
        }

        // The transpose pass visits entire components in consumer-first order.
        // Ranking individual vertices by finish time alone can interleave cycles
        // with their descendants. Assign ranks as each component is collected.
        let mut rank = HashMap::new();
        let mut cycles = HashMap::new();
        for root in finished.into_iter().rev() {
            if !seen.remove(&root) {
                continue;
            }
            let mut component = vec![root];
            let mut pos = 0;
            while pos < component.len() {
                let key = component[pos];
                rank.insert(key, rank.len());
                if let Some(consumers) = parents.get(&key) {
                    component.extend(consumers.iter().copied().filter(|k| seen.remove(k)));
                }
                pos += 1;
            }
            if component.len() > 1 || parents.get(&root).is_some_and(|p| p.contains(&root)) {
                let witness = cycle_excerpt(&component, &active);
                for key in component {
                    active.remove(&key);
                    cycles.insert(key, witness.clone());
                }
            }
        }
        Ok(Self {
            recipes: active,
            rank,
            cycles,
        })
    }

    /// Process a demanded key once, after all consumers have contributed.
    /// Sparse scratch space is bounded by the request, independent of catalog size.
    pub fn plan(
        &self,
        key: Key,
        amount: u64,
        free: impl Fn(Key) -> u64,
    ) -> Result<Plan, PlanError> {
        if !(1..=MAX_UNITS).contains(&amount) {
            return Err(PlanError::InvalidAmount);
        }
        // A key outside the catalog can still be withdrawn from stock.
        let mut queue =
            BinaryHeap::from([Reverse((self.rank.get(&key).copied().unwrap_or(0), key))]);
        let mut demand = HashMap::from([(key, amount)]);
        let mut plan = Plan::default();
        let mut shortages = Vec::new();
        let mut batches_left = MAX_BATCHES;
        let mut edges_left = MAX_EDGES;

        while let Some(Reverse((_, key))) = queue.pop() {
            let needed = demand[&key];
            let take = needed.min(free(key));
            if take > 0 {
                plan.withdrawals.push((key, take));
            }
            let deficit = needed - take;
            if deficit == 0 {
                continue;
            }
            let Some(recipe) = self.recipes.get(&key) else {
                shortages.push(Shortage {
                    key,
                    missing: deficit,
                    cycle: self.cycles.get(&key).cloned().unwrap_or_default(),
                });
                continue;
            };
            let batches = deficit.div_ceil(recipe.amount);
            batches_left = batches_left
                .checked_sub(batches)
                .ok_or(PlanError::BatchLimit)?;
            edges_left = edges_left
                .checked_sub(recipe.inputs.len())
                .ok_or(PlanError::EdgeLimit)?;
            let produced = batches
                .checked_mul(recipe.amount)
                .ok_or(PlanError::Overflow)?;
            plan.steps.push(Step {
                output: key,
                batches,
                surplus: produced - deficit,
            });
            for &(input, units) in &recipe.inputs {
                let additional = units.checked_mul(batches).ok_or(PlanError::Overflow)?;
                if let Some(total) = demand.get_mut(&input) {
                    *total = total.checked_add(additional).ok_or(PlanError::Overflow)?;
                } else {
                    if demand.len() == MAX_KEYS {
                        return Err(PlanError::KeyLimit);
                    }
                    demand.insert(input, additional);
                    queue.push(Reverse((self.rank[&input], input)));
                }
            }
        }
        if !shortages.is_empty() {
            return Err(PlanError::Shortages(shortages));
        }
        plan.steps.reverse();
        Ok(plan)
    }
}

// Each member of a cyclic component has at least one internal edge.
// Follow one edge per member until a repeat proves a concrete cycle.
fn cycle_excerpt(component: &[Key], recipes: &HashMap<Key, Recipe>) -> Vec<Key> {
    let members: HashSet<_> = component.iter().copied().collect();
    let mut path = Vec::new();
    let mut positions = HashMap::new();
    let mut key = component[0];
    loop {
        if let Some(start) = positions.insert(key, path.len()) {
            path.push(key);
            return path[start..].iter().take(9).copied().collect();
        }
        path.push(key);
        key = recipes[&key]
            .inputs
            .iter()
            .find(|(k, _)| members.contains(k))
            .expect("cyclic component has an internal successor")
            .0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn recipe(output: Key, amount: u64, inputs: &[(Key, u64)]) -> Recipe {
        Recipe {
            output,
            amount,
            inputs: inputs.to_vec(),
        }
    }

    #[test]
    fn vent_shares_strips_and_rounds_once() {
        let catalog = Catalog::new(vec![
            recipe(0, 1, &[(1, 2), (2, 1)]),
            recipe(1, 1, &[(3, 2)]),
            recipe(2, 1, &[(3, 3)]),
            recipe(3, 4, &[(4, 1)]),
        ])
        .unwrap();
        let preview = |strips, billets| {
            catalog.plan(0, 1, |k| match k {
                3 => strips,
                4 => billets,
                _ => 0,
            })
        };
        let plan = preview(3, 1).unwrap();
        assert_eq!(plan.withdrawals, [(3, 3), (4, 1)]);
        assert_eq!(
            plan.steps[0],
            Step {
                output: 3,
                batches: 1,
                surplus: 0
            }
        );
        assert_eq!(plan.steps.last().unwrap().output, 0);
        let plan = preview(2, 2).unwrap();
        assert_eq!(
            plan.steps[0],
            Step {
                output: 3,
                batches: 2,
                surplus: 3
            }
        );
        assert_eq!(
            preview(2, 1),
            Err(PlanError::Shortages(vec![Shortage {
                key: 4,
                missing: 1,
                cycle: vec![]
            }]))
        );
    }

    #[test]
    fn direct_and_indirect_inputs_coalesce_before_using_stock() {
        let catalog = Catalog::new(vec![
            recipe(1, 1, &[(3, 1), (2, 1), (3, 2)]),
            recipe(2, 1, &[(3, 5)]),
        ])
        .unwrap();
        let plan = catalog.plan(1, 1, |k| if k == 3 { 8 } else { 0 }).unwrap();
        assert_eq!(plan.withdrawals, [(3, 8)]);
        assert_eq!(
            plan.steps.iter().map(|s| s.output).collect::<Vec<_>>(),
            [2, 1]
        );
    }

    #[test]
    fn cycles_disable_only_their_own_recipes_and_stock_can_cover_them() {
        let catalog = Catalog::new(vec![
            recipe(1, 1, &[(2, 1), (3, 1), (5, 1)]),
            recipe(2, 1, &[(2, 1)]),
            recipe(3, 1, &[(4, 1)]),
            recipe(4, 1, &[(3, 1), (5, 1)]),
        ])
        .unwrap();
        let Err(PlanError::Shortages(missing)) = catalog.plan(1, 1, |_| 0) else {
            panic!("expected both cycles and missing raw stock");
        };
        assert_eq!(missing.len(), 3);
        let witness = |k| &missing.iter().find(|m| m.key == k).unwrap().cycle;
        assert_eq!(witness(2), &[2, 2]);
        assert!(matches!(witness(3).as_slice(), [3, 4, 3] | [4, 3, 4]));
        assert!(witness(5).is_empty());
        let plan = catalog.plan(1, 1, |k| u64::from(k != 1)).unwrap();
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].output, 1);
    }

    #[test]
    fn stock_skips_deep_recipes_and_catalog_handles_sparse_keys() {
        let catalog =
            Catalog::new((0..10_000).map(|k| recipe(k, 1, &[(k + 1, 1)])).collect()).unwrap();
        let calls = Cell::new(0);
        let plan = catalog
            .plan(0, 1, |_| {
                calls.set(calls.get() + 1);
                1
            })
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert!(plan.steps.is_empty());
        assert_eq!(catalog.plan(0, 1, |_| 0), Err(PlanError::KeyLimit));
        assert_eq!(
            catalog
                .plan(Key::MAX, MAX_UNITS, |_| MAX_UNITS)
                .unwrap()
                .withdrawals,
            [(Key::MAX, MAX_UNITS)]
        );
    }

    #[test]
    fn validates_amounts_recipes_and_checked_arithmetic() {
        let raw = Catalog::new(vec![]).unwrap();
        for n in [0, MAX_UNITS + 1] {
            assert_eq!(raw.plan(0, n, |_| 1), Err(PlanError::InvalidAmount));
        }
        for r in [
            recipe(1, 0, &[(2, 1)]),
            recipe(1, 1, &[]),
            recipe(1, 1, &[(2, 0)]),
        ] {
            assert!(matches!(
                Catalog::new(vec![r]),
                Err(PlanError::InvalidRecipe(1))
            ));
        }
        let r = || recipe(0, 1, &[(1, u64::MAX)]);
        assert!(matches!(
            Catalog::new(vec![r(), r()]),
            Err(PlanError::DuplicateRecipe(0))
        ));
        assert!(matches!(
            Catalog::new(vec![recipe(0, 1, &[(1, u64::MAX), (1, 1)])]),
            Err(PlanError::Overflow)
        ));
        let catalog = Catalog::new(vec![r(), recipe(2, 1, &[(0, 1), (1, 1)])]).unwrap();
        assert_eq!(catalog.plan(0, 2, |_| 0), Err(PlanError::Overflow));
        assert_eq!(catalog.plan(2, 1, |_| 0), Err(PlanError::Overflow));
    }

    #[test]
    fn batch_and_edge_limits_apply_across_steps() {
        let catalog = Catalog::new(vec![
            recipe(0, 1, &[(1, MAX_BATCHES)]),
            recipe(1, 1, &[(2, 1)]),
        ])
        .unwrap();
        assert_eq!(catalog.plan(0, 1, |_| 0), Err(PlanError::BatchLimit));
        let inputs: Vec<_> = (100..132).map(|k| (k, 1)).collect();
        let mut recipes: Vec<_> = (1..=32).map(|k| recipe(k, 1, &inputs)).collect();
        recipes.push(recipe(0, 1, &(1..=32).map(|k| (k, 1)).collect::<Vec<_>>()));
        assert_eq!(
            Catalog::new(recipes).unwrap().plan(0, 1, |_| 0),
            Err(PlanError::EdgeLimit)
        );
    }
}
