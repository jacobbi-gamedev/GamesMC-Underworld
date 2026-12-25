//! Undirected storage networks for one resource identity at a time.
//!
//! Nodes own their quantities even when links change. The caller separates
//! resources, checks access and decides when to rebalance. Connections have
//! no rate limit, and zero-capacity nodes can relay a resource.

pub mod grid;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

/// Rejected operations leave both topology and quantities unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    DuplicateNode(u32),
    OverCapacity,
    UnknownNode(u32),
    SelfLoop,
    AlreadyConnected,
    NotConnected,
}

#[derive(Clone, Debug)]
struct Node {
    capacity: u64,
    amount: u64,
}

/// Each undirected edge is stored in both directions for neighbour lookup.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    nodes: BTreeMap<u32, Node>,
    links: BTreeSet<(u32, u32)>,
}

impl Graph {
    /// Create an empty network.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an isolated node. A repeated ID cannot overwrite existing stock.
    pub fn add(&mut self, id: u32, capacity: u64, amount: u64) -> Result<(), Error> {
        if amount > capacity {
            return Err(Error::OverCapacity);
        }
        match self.nodes.entry(id) {
            Entry::Occupied(_) => Err(Error::DuplicateNode(id)),
            Entry::Vacant(entry) => {
                entry.insert(Node { capacity, amount });
                Ok(())
            }
        }
    }

    /// Detach a node and return its (capacity, amount) to the caller.
    /// Only incident links are removed. Neighbours retain their stock.
    pub fn remove(&mut self, id: u32) -> Result<(u64, u64), Error> {
        let node = self.nodes.remove(&id).ok_or(Error::UnknownNode(id))?;
        while let Some(&(_, other)) = self.links.range((id, 0)..=(id, u32::MAX)).next() {
            self.links.remove(&(id, other));
            self.links.remove(&(other, id));
        }
        Ok((node.capacity, node.amount))
    }

    /// Return the quantity accepted into this node's remaining space.
    /// The caller retains any excess until it can try again.
    pub fn insert(&mut self, id: u32, requested: u64) -> Result<u64, Error> {
        let node = self.nodes.get_mut(&id).ok_or(Error::UnknownNode(id))?;
        let accepted = requested.min(node.capacity - node.amount);
        node.amount += accepted;
        Ok(accepted)
    }

    /// Withdraw up to the local stock and return the quantity released.
    /// Connected nodes are untouched until the caller requests distribution.
    pub fn extract(&mut self, id: u32, requested: u64) -> Result<u64, Error> {
        let node = self.nodes.get_mut(&id).ok_or(Error::UnknownNode(id))?;
        let released = requested.min(node.amount);
        node.amount -= released;
        Ok(released)
    }

    fn check_pair(&self, a: u32, b: u32) -> Result<(), Error> {
        for id in [a, b] {
            if !self.nodes.contains_key(&id) {
                return Err(Error::UnknownNode(id));
            }
        }
        if a == b {
            return Err(Error::SelfLoop);
        }
        Ok(())
    }

    /// Add an undirected link. Joining components never transfers stock.
    pub fn connect(&mut self, a: u32, b: u32) -> Result<(), Error> {
        self.check_pair(a, b)?;
        if !self.links.insert((a, b)) {
            return Err(Error::AlreadyConnected);
        }
        self.links.insert((b, a));
        Ok(())
    }

    /// Remove one undirected link. Alternate paths remain usable.
    pub fn disconnect(&mut self, a: u32, b: u32) -> Result<(), Error> {
        self.check_pair(a, b)?;
        if !self.links.remove(&(a, b)) {
            return Err(Error::NotConnected);
        }
        self.links.remove(&(b, a));
        Ok(())
    }

    /// Read a node's current stock, including zero for an empty node.
    pub fn amount(&self, id: u32) -> Option<u64> {
        self.nodes.get(&id).map(|node| node.amount)
    }

    /// Return all reachable nodes, including the starting node, in ID order.
    pub fn component(&self, id: u32) -> Result<Vec<u32>, Error> {
        if !self.nodes.contains_key(&id) {
            return Err(Error::UnknownNode(id));
        }
        let mut ids = self.traverse(id, &mut BTreeSet::new());
        ids.sort_unstable();
        Ok(ids)
    }

    fn traverse(&self, start: u32, seen: &mut BTreeSet<u32>) -> Vec<u32> {
        let mut ids = vec![start];
        seen.insert(start);
        let mut cursor = 0;
        while let Some(&id) = ids.get(cursor) {
            for &(_, other) in self.links.range((id, 0)..=(id, u32::MAX)) {
                if seen.insert(other) {
                    ids.push(other);
                }
            }
            cursor += 1;
        }
        ids
    }

    /// Balance each component in proportion to capacity. Round down, then
    /// give spare units to the largest remainders, breaking ties by lower ID.
    /// Returns units received, counted once regardless of path length.
    ///
    /// A second pass without changes moves zero. The traversal and rounding
    /// use O((V + E) log(V + 1)) time and O(V) temporary space.
    pub fn distribute(&mut self) -> u128 {
        let mut seen = BTreeSet::new();
        let mut moved = 0;
        for start in self.nodes.keys().copied().collect::<Vec<_>>() {
            if seen.contains(&start) {
                continue;
            }
            let ids = self.traverse(start, &mut seen);
            moved += self.balance(ids);
        }
        moved
    }

    /// Share the stock of `ids` among them as `distribute` does. The caller knows that they are
    /// connected; nodes without capacity may be left out. Each ID may appear once.
    fn balance(&mut self, ids: Vec<u32>) -> u128 {
        if ids.len() < 2 {
            return 0;
        }
        // At most 2^32 nodes with u64 quantities, so sums fit in 96 bits.
        let mut stock = 0_u128;
        let mut capacity = 0_u128;
        for node in ids.iter().filter_map(|id| self.nodes.get(id)) {
            stock += u128::from(node.amount);
            capacity += u128::from(node.capacity);
        }
        if stock == 0 || stock == capacity {
            return 0;
        }

        let mut moved = 0;
        let mut spare = stock;
        let mut targets = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(node) = self.nodes.get(&id) {
                let (whole, remainder) = share(stock, node.capacity, capacity);
                spare -= u128::from(whole);
                targets.push((Reverse(remainder), id, whole));
            }
        }
        if spare > 0 {
            targets.sort_unstable();
        }
        // The spare count is the sum of fractions, hence strictly less
        // than the number of positive fractions whenever any exist.
        // Only a node with a positive fraction can receive a round-up.
        for (_, id, whole) in targets {
            let extra = u64::from(spare > 0);
            spare -= u128::from(extra);
            let target = whole + extra;
            if let Some(node) = self.nodes.get_mut(&id) {
                moved += u128::from(target.saturating_sub(node.amount));
                node.amount = target;
            }
        }
        moved
    }
}

// Exact quotient and remainder of stock * weight / capacity for a nonempty,
// nonfull component. The quotient never exceeds the node's u64 capacity.
fn share(stock: u128, weight: u64, capacity: u128) -> (u64, u128) {
    if let Some(product) = stock.checked_mul(u128::from(weight)) {
        return ((product / capacity) as u64, product % capacity);
    }
    // The full product may need 160 bits. Extend the weight prefix by one
    // bit per step. Only the remainder needs scaling, and 2r + stock < 3*2^96.
    let mut quotient = 0_u64;
    let mut remainder = 0_u128;
    for bit in (0..64).rev() {
        remainder *= 2;
        if weight & (1_u64 << bit) != 0 {
            remainder += stock;
        }
        quotient = quotient * 2 + (remainder / capacity) as u64;
        remainder %= capacity;
    }
    (quotient, remainder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_a_bridge_returns_its_stock_and_detaches_both_directions() {
        let mut graph = Graph::new();
        for id in [0, 1, 2, u32::MAX] {
            graph.add(id, 10, 7).unwrap();
        }
        graph.connect(0, 1).unwrap();
        graph.connect(1, u32::MAX).unwrap();
        graph.connect(0, 2).unwrap();
        assert_eq!(graph.remove(1), Ok((10, 7)));
        assert_eq!(graph.amount(1), None);
        assert_eq!(graph.remove(1), Err(Error::UnknownNode(1)));
        assert_eq!(graph.component(0), Ok(vec![0, 2]));
        assert_eq!(graph.component(u32::MAX), Ok(vec![u32::MAX]));
        assert_eq!(graph.amount(0), Some(7));
        assert_eq!(graph.amount(u32::MAX), Some(7));
        graph.add(1, 5, 0).unwrap();
        assert_eq!(graph.component(1), Ok(vec![1]));
        assert_eq!(graph.remove(1), Ok((5, 0)));
    }

    #[test]
    fn local_transfers_respect_capacity_and_stock_even_at_integer_limits() {
        let mut graph = Graph::new();
        graph.add(1, u64::MAX, 4).unwrap();
        graph.add(2, 10, 5).unwrap();
        graph.add(3, 0, 0).unwrap();
        graph.connect(1, 2).unwrap();
        graph.connect(2, 3).unwrap();
        assert_eq!(graph.insert(1, u64::MAX), Ok(u64::MAX - 4));
        assert_eq!(graph.insert(1, 1), Ok(0));
        assert_eq!(graph.extract(1, 3), Ok(3));
        assert_eq!(graph.extract(1, u64::MAX), Ok(u64::MAX - 3));
        assert_eq!(graph.extract(1, 1), Ok(0));
        assert_eq!(graph.amount(1), Some(0));
        assert_eq!(graph.insert(3, 1), Ok(0));
        assert_eq!(graph.extract(3, 1), Ok(0));
        assert_eq!(graph.insert(2, 0), Ok(0));
        assert_eq!(graph.extract(2, 0), Ok(0));
        assert_eq!(graph.amount(2), Some(5));
        assert_eq!(graph.insert(4, 1), Err(Error::UnknownNode(4)));
        assert_eq!(graph.extract(4, 1), Err(Error::UnknownNode(4)));
    }

    #[test]
    fn invalid_changes_leave_the_graph_intact() {
        let mut graph = Graph::new();
        assert_eq!(graph.distribute(), 0);
        assert_eq!(graph.add(1, 0, 1), Err(Error::OverCapacity));
        assert_eq!(graph.amount(1), None);
        assert_eq!(graph.component(1), Err(Error::UnknownNode(1)));
        graph.add(1, 9, 8).unwrap();
        assert_eq!(graph.add(1, 9, 3), Err(Error::DuplicateNode(1)));
        assert_eq!(graph.connect(1, 1), Err(Error::SelfLoop));
        assert_eq!(graph.connect(1, 2), Err(Error::UnknownNode(2)));
        graph.add(2, 9, 0).unwrap();
        assert_eq!(graph.disconnect(2, 1), Err(Error::NotConnected));
        assert_eq!(graph.component(1), Ok(vec![1]));
        graph.connect(2, 1).unwrap();
        assert_eq!(graph.connect(1, 2), Err(Error::AlreadyConnected));
        assert_eq!(graph.component(2), Ok(vec![1, 2]));
        assert_eq!(graph.amount(1), Some(8));
    }

    #[test]
    fn cutting_a_cycle_then_a_bridge_preserves_each_nodes_stock() {
        let mut graph = Graph::new();
        graph.add(0, 4, 4).unwrap();
        graph.add(1, 0, 0).unwrap();
        graph.add(u32::MAX, 12, 0).unwrap();
        graph.connect(0, 1).unwrap();
        graph.connect(1, u32::MAX).unwrap();
        graph.connect(u32::MAX, 0).unwrap();
        graph.disconnect(0, u32::MAX).unwrap();
        assert_eq!(graph.component(u32::MAX), Ok(vec![0, 1, u32::MAX]));
        graph.disconnect(1, 0).unwrap();
        assert_eq!(graph.distribute(), 0);
        assert_eq!(graph.amount(0), Some(4));
        graph.connect(1, 0).unwrap();
        assert_eq!(graph.amount(u32::MAX), Some(0));
        assert_eq!(graph.distribute(), 3);
        assert_eq!(graph.amount(0), Some(1));
        assert_eq!(graph.amount(1), Some(0));
        assert_eq!(graph.amount(u32::MAX), Some(3));
        assert_eq!(graph.distribute(), 0);
    }

    #[test]
    fn largest_fraction_precedes_id_and_equal_fractions_use_lower_id() {
        let mut graph = Graph::new();
        for (id, capacity, amount) in [(7, 2, 0), (3, 1, 1), (2, 1, 1)] {
            graph.add(id, capacity, amount).unwrap();
        }
        graph.connect(7, 3).unwrap();
        graph.connect(3, 2).unwrap();
        assert_eq!(graph.distribute(), 1);
        assert_eq!(graph.amount(7), Some(1));
        assert_eq!(graph.amount(2), Some(1));
        assert_eq!(graph.amount(3), Some(0));
        graph.add(8, 3, 0).unwrap();
        graph.connect(7, 8).unwrap();
        assert_eq!(graph.distribute(), 1);
        assert_eq!(graph.amount(8), Some(1));
        assert_eq!(graph.amount(7), Some(1));
        assert_eq!(graph.amount(2), Some(0));
    }

    #[test]
    fn wide_products_and_total_movement_exceed_the_narrow_types() {
        let mut graph = Graph::new();
        for id in 0..6 {
            graph
                .add(id, u64::MAX, if id < 3 { u64::MAX } else { 0 })
                .unwrap();
            if id > 0 {
                graph.connect(0, id).unwrap();
            }
        }
        let half = u64::MAX / 2;
        assert_eq!(graph.distribute(), 3 * u128::from(half));
        for id in 0..6 {
            assert_eq!(graph.amount(id), Some(half + u64::from(id < 3)));
        }
        assert_eq!(graph.distribute(), 0);
    }
}
