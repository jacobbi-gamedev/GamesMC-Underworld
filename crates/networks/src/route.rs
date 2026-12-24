//! Shortest paths inside one network, for things that travel one by one.
use super::graph::Networks;
use super::{NetError, NodeId};
use std::collections::BTreeMap;

struct Step {
    node: NodeId,
    distance: u32,
    /// Index of the previous step. The first step names itself.
    from: usize,
}

/// Every node reachable from one start. Keep it while [`super::Summary::shape`] is unchanged.
pub struct Routes {
    /// Nearest first, then by id.
    steps: Vec<Step>,
    index: BTreeMap<NodeId, usize>,
}

impl Networks {
    /// Search the whole network of `from`. Among equally short paths the choice depends only on
    /// node ids.
    pub fn routes(&self, from: NodeId) -> Result<Routes, NetError> {
        let start = self.slot(from)?;
        let mut seen = vec![false; self.slot_count()];
        *seen.get_mut(start).ok_or(NetError::Internal)? = true;
        let mut steps = Vec::new();
        // One distance at a time: the node, its slot and the step that found it.
        let mut layer = vec![(from, start, 0)];
        let mut distance = 0u32;
        while !layer.is_empty() {
            layer.sort_unstable();
            let mut next = Vec::new();
            // Finding nodes in id order gives each one the previous step with the smallest id.
            for (node, slot, from) in layer {
                let at = steps.len();
                steps.push(Step {
                    node,
                    distance,
                    from,
                });
                for &(other, slot) in self.links(slot)? {
                    let seen = seen.get_mut(slot).ok_or(NetError::Internal)?;
                    if !std::mem::replace(seen, true) {
                        next.push((other, slot, at));
                    }
                }
            }
            layer = next;
            distance = distance.saturating_add(1);
        }
        let index = steps.iter().enumerate().map(|(at, s)| (s.node, at));
        Ok(Routes {
            index: index.collect(),
            steps,
        })
    }
}

impl Routes {
    /// All reachable nodes with their distance, nearest first, then by id. The start is included.
    pub fn iter(&self) -> impl Iterator<Item = (NodeId, u32)> + '_ {
        self.steps.iter().map(|s| (s.node, s.distance))
    }

    pub fn distance(&self, to: NodeId) -> Option<u32> {
        let at = *self.index.get(&to)?;
        self.steps.get(at).map(|s| s.distance)
    }

    /// The nodes from the start to `to`, both included.
    pub fn path(&self, to: NodeId) -> Option<Vec<NodeId>> {
        let mut at = *self.index.get(&to)?;
        let mut path = Vec::new();
        loop {
            let step = self.steps.get(at)?;
            path.push(step.node);
            if step.from == at {
                break;
            }
            at = step.from;
        }
        path.reverse();
        Some(path)
    }
}
