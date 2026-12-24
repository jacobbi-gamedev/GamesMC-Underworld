//! Connected components that share one line content and survive cuts at the cost of the smaller side.
use super::flow::Cursors;
use super::{Content, NetError, NodeId};
use std::collections::{BTreeMap, VecDeque};

/// A handle for the current session. It can change on any join or split, so ask
/// [`Networks::network_of`] again after a change and never save it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NetId(u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Summary {
    /// `None` when the line is empty, which also means that any kind may enter.
    pub content: Option<Content>,
    pub capacity: u64,
    pub nodes: usize,
    /// Changes whenever a node or link of this network does. Compare it to reuse [`super::Routes`].
    pub shape: u64,
}

type Slot = usize;

/// The search group of nodes that are being removed.
const REMOVED: usize = usize::MAX;

struct Node {
    id: NodeId,
    capacity: u64,
    net: NetId,
    /// Position in the member list of its network.
    place: usize,
    /// Ordered by id, so no result depends on the order of insertion.
    links: Vec<(NodeId, Slot)>,
    /// The last search that reached this node, and for which group.
    search: u64,
    group: usize,
}

pub(super) struct Net {
    members: Vec<Slot>,
    pub(super) capacity: u64,
    pub(super) content: Option<Content>,
    shape: u64,
    /// Changes with the shape and with every committed plan.
    pub(super) stamp: u64,
    pub(super) cursors: Cursors,
}

/// All networks of one sort in one level, for example its energy networks.
#[derive(Default)]
pub struct Networks {
    slots: BTreeMap<NodeId, Slot>,
    nodes: Vec<Option<Node>>,
    free: Vec<Slot>,
    nets: BTreeMap<NetId, Net>,
    next_net: u64,
    stamp: u64,
    search: u64,
}

/// One side of a cut.
struct Part {
    /// The rank of its smallest node next to the cut. This orders the rounding.
    rank: usize,
    /// `None` for the last side, which was not searched to the end and keeps the network.
    members: Option<Vec<Slot>>,
}

struct Group {
    parent: usize,
    rank: usize,
    done: Vec<Slot>,
    todo: Vec<Slot>,
}

/// Hands out a whole in proportion to capacity. Rounding the running total instead of each share
/// makes the shares add up exactly, and none exceeds its own capacity.
struct Divider {
    amount: u64,
    capacity: u64,
    seen: u64,
    given: u64,
}

impl Divider {
    fn new(amount: u64, capacity: u64) -> Self {
        Self {
            amount,
            capacity,
            seen: 0,
            given: 0,
        }
    }

    fn next(&mut self, capacity: u64) -> Result<u64, NetError> {
        self.seen = self
            .seen
            .checked_add(capacity)
            .filter(|&n| n <= self.capacity)
            .ok_or(NetError::Internal)?;
        let due = (u128::from(self.amount) * u128::from(self.seen))
            .checked_div(u128::from(self.capacity))
            .unwrap_or(0);
        let due = u64::try_from(due).map_err(|_| NetError::Internal)?;
        let share = due.checked_sub(self.given).ok_or(NetError::Internal)?;
        self.given = due;
        Ok(share)
    }
}

fn portion(whole: Option<Content>, amount: u64) -> Option<Content> {
    whole
        .filter(|_| amount > 0)
        .map(|c| Content { amount, ..c })
}

impl Networks {
    pub fn network_of(&self, node: NodeId) -> Option<NetId> {
        let slot = *self.slots.get(&node)?;
        self.node(slot).ok().map(|n| n.net)
    }

    pub fn summary(&self, net: NetId) -> Option<Summary> {
        self.nets.get(&net).map(|n| Summary {
            content: n.content,
            capacity: n.capacity,
            nodes: n.members.len(),
            shape: n.shape,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = NetId> + '_ {
        self.nets.keys().copied()
    }

    /// What each node should save, in id order. The shares add up to the line content exactly.
    pub fn shares(&self, net: NetId) -> Result<Vec<(NodeId, Option<Content>)>, NetError> {
        let net = self.nets.get(&net).ok_or(NetError::UnknownNetwork)?;
        let mut nodes = Vec::with_capacity(net.members.len());
        for &slot in &net.members {
            let node = self.node(slot)?;
            nodes.push((node.id, node.capacity));
        }
        nodes.sort_unstable();
        let mut divider = Divider::new(net.content.map_or(0, |c| c.amount), net.capacity);
        nodes
            .into_iter()
            .map(|(id, capacity)| Ok((id, portion(net.content, divider.next(capacity)?))))
            .collect()
    }

    /// Add a placed or loaded node with the share it saved. It starts as a network of its own.
    pub fn insert(
        &mut self,
        id: NodeId,
        capacity: u64,
        content: Option<Content>,
    ) -> Result<NetId, NetError> {
        if self.slots.contains_key(&id) {
            return Err(NetError::NodeExists(id));
        }
        if content.is_some_and(|c| c.amount > capacity) {
            return Err(NetError::OverCapacity(id));
        }
        let slot = self.free.pop().unwrap_or(self.nodes.len());
        if slot == self.nodes.len() {
            self.nodes.push(None);
        }
        let net = self.fresh_net();
        *self.nodes.get_mut(slot).ok_or(NetError::Internal)? = Some(Node {
            id,
            capacity,
            net,
            place: 0,
            links: Vec::new(),
            search: 0,
            group: 0,
        });
        let stamp = self.fresh_stamp();
        self.nets.insert(
            net,
            Net {
                members: vec![slot],
                capacity,
                content: content.filter(|c| c.amount > 0),
                shape: stamp,
                stamp,
                cursors: Cursors::default(),
            },
        );
        self.slots.insert(id, slot);
        Ok(net)
    }

    /// Link two present nodes and join their networks. Linking them again changes nothing.
    /// Two lines that hold different kinds stay apart and give [`NetError::KindConflict`].
    pub fn connect(&mut self, a: NodeId, b: NodeId) -> Result<NetId, NetError> {
        let (slot_a, slot_b) = (self.slot(a)?, self.slot(b)?);
        if a == b {
            return Err(NetError::SelfLink(a));
        }
        let (node_a, node_b) = (self.node(slot_a)?, self.node(slot_b)?);
        let (net_a, net_b) = (node_a.net, node_b.net);
        let (Err(at_a), Err(at_b)) = (node_a.link(b), node_b.link(a)) else {
            return Ok(net_a);
        };
        let net = if net_a == net_b {
            net_a
        } else {
            self.join(net_a, net_b)?
        };
        self.node_mut(slot_a)?.links.insert(at_a, (b, slot_b));
        self.node_mut(slot_b)?.links.insert(at_b, (a, slot_a));
        self.touch(net)?;
        Ok(net)
    }

    /// Remove a link. Returns false if there was none. When this cuts the network, each side takes
    /// its share by capacity.
    pub fn disconnect(&mut self, a: NodeId, b: NodeId) -> Result<bool, NetError> {
        let (slot_a, slot_b) = (self.slot(a)?, self.slot(b)?);
        let (Ok(at_a), Ok(at_b)) = (self.node(slot_a)?.link(b), self.node(slot_b)?.link(a)) else {
            return Ok(false);
        };
        let net = self.node(slot_a)?.net;
        self.node_mut(slot_a)?.links.remove(at_a);
        self.node_mut(slot_b)?.links.remove(at_b);
        let seeds = if a < b {
            [slot_a, slot_b]
        } else {
            [slot_b, slot_a]
        };
        let parts = self.search(&seeds, &[])?;
        self.divide(net, &[], parts)?;
        Ok(true)
    }

    /// Remove broken or unloading nodes in one step and return what each one held, in id order.
    /// The caller saves, drops or destroys that content; it is no longer in any network.
    ///
    /// Pass a whole chunk at once. The cost is one search, not one for each node.
    pub fn remove(&mut self, nodes: &[NodeId]) -> Result<Vec<(NodeId, Option<Content>)>, NetError> {
        let mut nodes = nodes.to_vec();
        nodes.sort_unstable();
        nodes.dedup();
        let mut by_net = BTreeMap::<NetId, Vec<Slot>>::new();
        for id in nodes {
            let slot = self.slot(id)?;
            by_net.entry(self.node(slot)?.net).or_default().push(slot);
        }
        let mut held = Vec::new();
        for (net, removed) in by_net {
            let seeds = self.border(&removed)?;
            let parts = self.search(&seeds, &removed)?;
            held.extend(self.divide(net, &removed, parts)?);
            for slot in removed {
                let node = self
                    .nodes
                    .get_mut(slot)
                    .and_then(Option::take)
                    .ok_or(NetError::Internal)?;
                for (_, other) in node.links {
                    // Another removed node may already be gone.
                    if let Ok(other) = self.node_mut(other)
                        && let Ok(at) = other.link(node.id)
                    {
                        other.links.remove(at);
                    }
                }
                self.slots.remove(&node.id);
                self.free.push(slot);
            }
        }
        held.sort_unstable_by_key(|&(id, _)| id);
        Ok(held)
    }

    /// The remaining neighbours of the removed nodes, in id order.
    fn border(&self, removed: &[Slot]) -> Result<Vec<Slot>, NetError> {
        let mut gone = removed.to_vec();
        gone.sort_unstable();
        let mut border = Vec::new();
        for &slot in removed {
            let links = &self.node(slot)?.links;
            border.extend(links.iter().filter(|l| gone.binary_search(&l.1).is_err()));
        }
        border.sort_unstable();
        border.dedup();
        Ok(border.into_iter().map(|(_, slot)| slot).collect())
    }

    /// Find the sides of a cut by searching from every seed in turn, one node at a time. Searches
    /// that meet continue as one. It stops when one side is left, so cutting off a small piece is
    /// cheap in a network of any size. Changes nothing but search marks.
    fn search(&mut self, seeds: &[Slot], removed: &[Slot]) -> Result<Vec<Part>, NetError> {
        self.search = self.search.wrapping_add(1);
        for &slot in removed {
            self.claim(slot, REMOVED)?;
        }
        let mut groups = Vec::with_capacity(seeds.len());
        for (rank, &slot) in seeds.iter().enumerate() {
            self.claim(slot, rank)?;
            groups.push(Group {
                parent: rank,
                rank,
                done: Vec::new(),
                todo: vec![slot],
            });
        }
        let mut open = groups.len();
        let mut turns: VecDeque<usize> = (0..groups.len()).collect();
        while open > 1 {
            let mine = turns.pop_front().ok_or(NetError::Internal)?;
            let group = groups.get_mut(mine).ok_or(NetError::Internal)?;
            if group.parent != mine {
                continue;
            }
            let slot = group.todo.pop().ok_or(NetError::Internal)?;
            group.done.push(slot);
            let mut root = mine;
            let mut next = 0;
            while let Some(&(_, other)) = self.node(slot)?.links.get(next) {
                next += 1;
                let seen = self.node(other)?;
                if seen.search != self.search {
                    self.claim(other, root)?;
                    let group = groups.get_mut(root).ok_or(NetError::Internal)?;
                    group.todo.push(other);
                } else if seen.group != REMOVED {
                    let theirs = root_of(&groups, seen.group)?;
                    if theirs != root {
                        root = unite(&mut groups, root, theirs)?;
                        open -= 1;
                    }
                }
            }
            // If the other group became the root, it still has its own turn waiting.
            if root == mine {
                if groups.get(mine).is_some_and(|g| g.todo.is_empty()) {
                    open -= 1;
                } else {
                    turns.push_back(mine);
                }
            }
        }
        let mut parts: Vec<Part> = groups
            .into_iter()
            .enumerate()
            .filter(|(at, group)| group.parent == *at)
            .map(|(_, group)| Part {
                rank: group.rank,
                members: group.todo.is_empty().then_some(group.done),
            })
            .collect();
        parts.sort_unstable_by_key(|p| p.rank);
        Ok(parts)
    }

    /// Share the line between the removed nodes and the sides of the cut, in that order, and give
    /// every complete side its own network.
    fn divide(
        &mut self,
        net: NetId,
        removed: &[Slot],
        parts: Vec<Part>,
    ) -> Result<Vec<(NodeId, Option<Content>)>, NetError> {
        let old = self.nets.get(&net).ok_or(NetError::Internal)?;
        let (whole, total, cursors) = (old.content, old.capacity, old.cursors);
        let mut divider = Divider::new(whole.map_or(0, |c| c.amount), total);
        let mut held = Vec::with_capacity(removed.len());
        let mut rest = total;
        for &slot in removed {
            let node = self.node(slot)?;
            rest = rest.checked_sub(node.capacity).ok_or(NetError::Internal)?;
            held.push((node.id, portion(whole, divider.next(node.capacity)?)));
        }
        let mut capacities = Vec::with_capacity(parts.len());
        for part in &parts {
            let mut capacity = 0u64;
            for &slot in part.members.iter().flatten() {
                // Cannot overflow: it is a part of the whole.
                capacity = capacity.wrapping_add(self.node(slot)?.capacity);
            }
            rest = rest.checked_sub(capacity).ok_or(NetError::Internal)?;
            capacities.push(capacity);
        }
        let mut sides = Vec::with_capacity(parts.len());
        for (part, capacity) in parts.into_iter().zip(capacities) {
            let capacity = if part.members.is_some() {
                capacity
            } else {
                rest
            };
            let content = portion(whole, divider.next(capacity)?);
            sides.push((part.members, capacity, content));
        }

        for &slot in removed {
            self.leave(net, slot)?;
        }
        if sides.is_empty() {
            self.nets.remove(&net);
        }
        for (members, capacity, content) in sides {
            let stamp = self.fresh_stamp();
            let Some(members) = members else {
                let net = self.nets.get_mut(&net).ok_or(NetError::Internal)?;
                (net.capacity, net.content) = (capacity, content);
                (net.shape, net.stamp) = (stamp, stamp);
                continue;
            };
            let side = self.fresh_net();
            for (place, &slot) in members.iter().enumerate() {
                self.leave(net, slot)?;
                let node = self.node_mut(slot)?;
                (node.net, node.place) = (side, place);
            }
            self.nets.insert(
                side,
                Net {
                    members,
                    capacity,
                    content,
                    shape: stamp,
                    stamp,
                    cursors,
                },
            );
        }
        Ok(held)
    }

    /// Move the smaller network into the larger one.
    fn join(&mut self, a: NetId, b: NetId) -> Result<NetId, NetError> {
        let net_a = self.nets.get(&a).ok_or(NetError::Internal)?;
        let net_b = self.nets.get(&b).ok_or(NetError::Internal)?;
        let capacity = net_a
            .capacity
            .checked_add(net_b.capacity)
            .ok_or(NetError::CapacityOverflow)?;
        let content = match (net_a.content, net_b.content) {
            (Some(x), Some(y)) if x.kind != y.kind => {
                return Err(NetError::KindConflict(x.kind, y.kind));
            }
            (Some(x), Some(y)) => Some(Content {
                kind: x.kind,
                // Cannot overflow: each amount is at most its capacity.
                amount: x.amount.wrapping_add(y.amount),
            }),
            (x, y) => x.or(y),
        };
        let cursors = net_a.cursors.later(net_b.cursors);
        let (keep, gone) = if net_a.members.len() >= net_b.members.len() {
            (a, b)
        } else {
            (b, a)
        };
        let moved = self.nets.remove(&gone).ok_or(NetError::Internal)?.members;
        let kept = self.nets.get_mut(&keep).ok_or(NetError::Internal)?;
        let first = kept.members.len();
        kept.members.extend(&moved);
        (kept.capacity, kept.content, kept.cursors) = (capacity, content, cursors);
        for (offset, slot) in moved.into_iter().enumerate() {
            let node = self.node_mut(slot)?;
            (node.net, node.place) = (keep, first + offset);
        }
        Ok(keep)
    }

    fn leave(&mut self, net: NetId, slot: Slot) -> Result<(), NetError> {
        let place = self.node(slot)?.place;
        let members = &mut self.nets.get_mut(&net).ok_or(NetError::Internal)?.members;
        if members.get(place) != Some(&slot) {
            return Err(NetError::Internal);
        }
        members.swap_remove(place);
        if let Some(&moved) = members.get(place) {
            self.node_mut(moved)?.place = place;
        }
        Ok(())
    }

    fn claim(&mut self, slot: Slot, group: usize) -> Result<(), NetError> {
        let search = self.search;
        let node = self.node_mut(slot)?;
        (node.search, node.group) = (search, group);
        Ok(())
    }

    fn touch(&mut self, net: NetId) -> Result<(), NetError> {
        let stamp = self.fresh_stamp();
        let net = self.nets.get_mut(&net).ok_or(NetError::Internal)?;
        (net.shape, net.stamp) = (stamp, stamp);
        Ok(())
    }

    fn fresh_net(&mut self) -> NetId {
        self.next_net = self.next_net.wrapping_add(1);
        NetId(self.next_net)
    }

    pub(super) fn fresh_stamp(&mut self) -> u64 {
        self.stamp = self.stamp.wrapping_add(1);
        self.stamp
    }

    pub(super) fn net(&self, net: NetId) -> Result<&Net, NetError> {
        self.nets.get(&net).ok_or(NetError::UnknownNetwork)
    }

    pub(super) fn net_mut(&mut self, net: NetId) -> Result<&mut Net, NetError> {
        self.nets.get_mut(&net).ok_or(NetError::UnknownNetwork)
    }

    pub(super) fn links(&self, slot: Slot) -> Result<&[(NodeId, Slot)], NetError> {
        Ok(&self.node(slot)?.links)
    }

    /// Every slot is below this number.
    pub(super) fn slot_count(&self) -> usize {
        self.nodes.len()
    }

    pub(super) fn slot(&self, id: NodeId) -> Result<Slot, NetError> {
        self.slots
            .get(&id)
            .copied()
            .ok_or(NetError::UnknownNode(id))
    }

    fn node(&self, slot: Slot) -> Result<&Node, NetError> {
        self.nodes
            .get(slot)
            .and_then(Option::as_ref)
            .ok_or(NetError::Internal)
    }

    fn node_mut(&mut self, slot: Slot) -> Result<&mut Node, NetError> {
        self.nodes
            .get_mut(slot)
            .and_then(Option::as_mut)
            .ok_or(NetError::Internal)
    }
}

impl Node {
    fn link(&self, other: NodeId) -> Result<usize, usize> {
        self.links.binary_search_by_key(&other, |&(id, _)| id)
    }
}

fn root_of(groups: &[Group], mut at: usize) -> Result<usize, NetError> {
    loop {
        let parent = groups.get(at).ok_or(NetError::Internal)?.parent;
        if parent == at {
            return Ok(at);
        }
        at = parent;
    }
}

/// Merge the smaller group into the larger, which also keeps [`root_of`] short.
fn unite(groups: &mut [Group], a: usize, b: usize) -> Result<usize, NetError> {
    let size = |at: usize| groups.get(at).map(|g| g.done.len() + g.todo.len());
    let (root, child) = if size(a) >= size(b) { (a, b) } else { (b, a) };
    let gone = groups.get_mut(child).ok_or(NetError::Internal)?;
    gone.parent = root;
    let (rank, done, todo) = (
        gone.rank,
        std::mem::take(&mut gone.done),
        std::mem::take(&mut gone.todo),
    );
    let kept = groups.get_mut(root).ok_or(NetError::Internal)?;
    kept.rank = kept.rank.min(rank);
    kept.done.extend(done);
    kept.todo.extend(todo);
    Ok(root)
}
