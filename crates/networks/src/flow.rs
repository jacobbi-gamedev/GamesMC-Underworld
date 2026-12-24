//! One step of transport: what every port gives and takes, planned before anything changes.
use super::graph::{NetId, Networks};
use super::{Content, Kind, NetError, NodeId};

/// Where a machine or tank touches a network: a conduit and one of its sides. The machine is not a
/// node, so two networks that touch the same machine stay separate.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PortId {
    pub node: NodeId,
    pub side: u8,
}

/// All amounts are limits for this step. Include the transfer rate, the stock and the free room.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Use {
    Provider(Content),
    /// Without a kind it accepts any.
    Consumer {
        kind: Option<Kind>,
        room: u64,
    },
    /// A battery or tank. It covers what providers and the line cannot, and takes what is left
    /// over. Set the kind of what it holds even when it is full or its `offer` is zero.
    Buffer {
        kind: Option<Kind>,
        offer: u64,
        room: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Port {
    pub id: PortId,
    pub usage: Use,
}

/// The port that last received an odd unit, for each way of sharing. Continuing behind it spreads
/// odd units evenly even if supply comes in a rhythm or ports appear and disappear.
#[derive(Clone, Copy, Default)]
pub(super) struct Cursors {
    supply: Option<PortId>,
    demand: Option<PortId>,
    discharge: Option<PortId>,
    charge: Option<PortId>,
}

impl Cursors {
    /// Does not depend on which network is named first.
    pub(super) fn later(self, other: Self) -> Self {
        Self {
            supply: self.supply.max(other.supply),
            demand: self.demand.max(other.demand),
            discharge: self.discharge.max(other.discharge),
            charge: self.charge.max(other.charge),
        }
    }
}

/// The result of [`Networks::plan`]. Move these amounts at the ports, then commit. Drop it to
/// cancel: nothing has changed yet.
#[must_use]
pub struct Plan {
    net: NetId,
    stamp: u64,
    line: Option<Content>,
    cursors: Cursors,
    kind: Option<Kind>,
    gives: Vec<(PortId, u64)>,
    takes: Vec<(PortId, u64)>,
    blocked: Vec<PortId>,
}

impl Plan {
    /// The one kind that moves. `None` when the line is empty and nothing is offered.
    pub fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// Amounts above zero that leave providers and buffers, in port order.
    pub fn gives(&self) -> &[(PortId, u64)] {
        &self.gives
    }

    /// Amounts above zero that enter consumers and buffers, in port order.
    pub fn takes(&self) -> &[(PortId, u64)] {
        &self.takes
    }

    /// Ports that offer another kind than the line holds. Show this to the player.
    pub fn blocked(&self) -> &[PortId] {
        &self.blocked
    }
}

impl Networks {
    /// Work out one step for one network. `ports` may be in any order.
    ///
    /// Consumers come first, supplied by providers, then the line, then buffers. Left-over supply
    /// fills the line, then buffers. Buffers never feed each other.
    ///
    /// The line content decides the kind. While the line is empty all offers must agree, otherwise
    /// this gives [`NetError::KindConflict`] and nothing moves until the player settles it.
    pub fn plan(&self, net: NetId, ports: &[Port]) -> Result<Plan, NetError> {
        let state = self.net(net)?;
        let mut ports = ports.to_vec();
        ports.sort_unstable_by_key(|p| p.id);
        for pair in ports.windows(2) {
            if let [a, b] = pair
                && a.id == b.id
            {
                return Err(NetError::RepeatedPort(a.id));
            }
        }
        let mut kind = state.content.map(|c| c.kind);
        for port in &ports {
            let at = self
                .network_of(port.id.node)
                .ok_or(NetError::UnknownNode(port.id.node))?;
            if at != net {
                return Err(NetError::ForeignPort(port.id));
            }
            if let Some(offered) = port.offers()?
                && state.content.is_none()
            {
                match kind {
                    Some(kind) if kind != offered => {
                        return Err(NetError::KindConflict(kind, offered));
                    }
                    _ => kind = Some(offered),
                }
            }
        }

        let mut blocked = Vec::new();
        let (mut supply, mut demand) = (Vec::new(), Vec::new());
        let (mut discharge, mut charge) = (Vec::new(), Vec::new());
        for port in &ports {
            if port.offers()?.is_some_and(|k| Some(k) != kind) {
                blocked.push(port.id);
                continue;
            }
            let fits = |own: Option<Kind>| own.is_none() || own == kind;
            match port.usage {
                Use::Provider(content) => supply.push((port.id, content.amount)),
                Use::Consumer { kind, room } if fits(kind) => demand.push((port.id, room)),
                Use::Buffer { kind, offer, room } if fits(kind) => {
                    discharge.push((port.id, offer));
                    charge.push((port.id, room));
                }
                _ => {}
            }
        }

        // Sums of u64 values fit in u128 for any number of ports.
        let line = state.content.map_or(0, |c| u128::from(c.amount));
        let supplied = sum(&supply);
        let used = sum(&demand).min(supplied + line + sum(&discharge));
        let direct = used.min(supplied);
        let from_line = (used - direct).min(line);
        let discharged = used - direct - from_line;
        let to_line = (supplied - direct).min(u128::from(state.capacity).saturating_sub(line));
        let charged = (supplied - direct - to_line).min(sum(&charge));

        let mut cursors = state.cursors;
        let mut gives = share(&supply, direct + to_line + charged, &mut cursors.supply);
        gives.extend(share(&discharge, discharged, &mut cursors.discharge));
        gives.sort_unstable();
        let mut takes = share(&demand, used, &mut cursors.demand);
        takes.extend(share(&charge, charged, &mut cursors.charge));
        takes.sort_unstable();
        let after = u64::try_from(line + to_line - from_line).map_err(|_| NetError::Internal)?;
        Ok(Plan {
            net,
            stamp: state.stamp,
            line: kind.filter(|_| after > 0).map(|kind| Content {
                kind,
                amount: after,
            }),
            cursors,
            kind,
            gives,
            takes,
            blocked,
        })
    }

    /// Apply a plan of this same `Networks` to the line, once its amounts have moved at the ports.
    /// Fails with [`NetError::StalePlan`] if the network changed since.
    pub fn commit(&mut self, plan: Plan) -> Result<(), NetError> {
        if self.net(plan.net)?.stamp != plan.stamp {
            return Err(NetError::StalePlan);
        }
        let stamp = self.fresh_stamp();
        let net = self.net_mut(plan.net)?;
        (net.content, net.cursors, net.stamp) = (plan.line, plan.cursors, stamp);
        Ok(())
    }
}

impl Port {
    fn offers(&self) -> Result<Option<Kind>, NetError> {
        match self.usage {
            Use::Provider(c) if c.amount > 0 => Ok(Some(c.kind)),
            Use::Buffer { kind, offer, .. } if offer > 0 => {
                kind.map(Some).ok_or(NetError::MissingKind(self.id))
            }
            _ => Ok(None),
        }
    }
}

fn sum(limits: &[(PortId, u64)]) -> u128 {
    limits.iter().map(|&(_, n)| u128::from(n)).sum()
}

/// Share `total` equally up to each limit. What small limits leave over goes to the others.
/// Odd units go round, starting behind `cursor`. `total` must not exceed the sum of the limits,
/// and `limits` must be in port order.
fn share(limits: &[(PortId, u64)], total: u128, cursor: &mut Option<PortId>) -> Vec<(PortId, u64)> {
    let mut sizes: Vec<u64> = limits.iter().map(|&(_, n)| n).collect();
    sizes.sort_unstable();
    let mut left = total;
    let mut waiting = sizes.len() as u128;
    let mut level = u128::MAX;
    for size in sizes {
        let equal = left / waiting;
        if u128::from(size) > equal {
            level = equal;
            break;
        }
        left -= u128::from(size);
        waiting -= 1;
    }
    let unmet = |n: u64| u128::from(n) > level;
    let odd = if level == u128::MAX {
        0
    } else {
        left % waiting
    };
    // Position, among the ports that want more, of the first one behind the cursor.
    let start = limits
        .iter()
        .filter(|&&(id, n)| unmet(n) && Some(id) <= *cursor)
        .count() as u128;
    let mut position = 0;
    let mut shares = Vec::new();
    for &(id, limit) in limits {
        let mut amount = u64::try_from(level).map_or(limit, |level| level.min(limit));
        if odd > 0 && unmet(limit) {
            let turn = (position + waiting - start % waiting) % waiting;
            position += 1;
            // Fits: this port's limit is above the level.
            amount += u64::from(turn < odd);
            if turn == odd - 1 {
                *cursor = Some(id);
            }
        }
        if amount > 0 {
            shares.push((id, amount));
        }
    }
    shares
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(values: &[u64]) -> Vec<(PortId, u64)> {
        let port = |n| PortId {
            node: NodeId(n),
            side: 0,
        };
        (0..).map(port).zip(values.iter().copied()).collect()
    }

    #[test]
    fn small_limits_are_met_first_and_the_rest_is_equal() {
        let mut cursor = None;
        let amounts = |values: &[u64], total, cursor: &mut _| -> Vec<u64> {
            let shares = share(&limits(values), total, cursor);
            shares.into_iter().map(|(_, n)| n).collect()
        };
        assert_eq!(amounts(&[1000, 5, 1000], 105, &mut cursor), [50, 5, 50]);
        assert_eq!(cursor, None);
        assert_eq!(amounts(&[3, 4], 7, &mut cursor), [3, 4]);
        assert_eq!(amounts(&[], 0, &mut cursor), [0; 0]);
        assert_eq!(amounts(&[7, 7, 7], 5, &mut cursor), [2, 2, 1]);
        assert_eq!(amounts(&[7, 7, 7], 5, &mut cursor), [2, 1, 2]);
        let huge = [u64::MAX; 3];
        let total = 3 * u128::from(u64::MAX);
        assert_eq!(amounts(&huge, total, &mut cursor), huge);
    }

    #[test]
    fn odd_units_even_out_in_any_rhythm() {
        for count in 1..8usize {
            for total in 0..20u128 {
                let limits = limits(&vec![9; count]);
                let total = total.min(9 * count as u128);
                let (mut cursor, mut got) = (None, vec![0u64; count]);
                for _ in 0..50 {
                    for (id, n) in share(&limits, total, &mut cursor) {
                        got[id.node.0 as usize] += n;
                    }
                    let (low, high) = (got.iter().min(), got.iter().max());
                    assert!(high.unwrap() - low.unwrap() <= 1, "{count} {total} {got:?}");
                }
            }
        }
    }
}
