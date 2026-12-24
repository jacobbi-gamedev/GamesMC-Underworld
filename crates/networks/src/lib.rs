//! Energy, fluid and item networks, independent of Horizon.
//!
//! [`Networks`] keeps which nodes are connected and what each network's line holds.
//! [`Networks::plan`] works out one step of transport and [`Networks::commit`] applies it.
//! [`Networks::routes`] finds paths, which is all that item transport needs.
//!
//! This file is also compiled as a module of the staged native mod, so items inside the crate are
//! reached with `super::`, never `crate::`.
#![forbid(unsafe_code)]
// A panic in a native hook can stop the game.
#![cfg_attr(
    not(test),
    deny(
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::string_slice,
        clippy::todo,
        clippy::unimplemented,
        clippy::unreachable,
        clippy::unwrap_used
    )
)]

pub mod flow;
pub mod graph;
pub mod route;

pub use flow::{Plan, Port, PortId, Use};
pub use graph::{NetId, Networks, Summary};
pub use route::Routes;

use std::{error::Error, fmt};

/// One conduit, named by the caller. Use a value that is the same after a reload, such as the
/// packed block position: every tie is broken by this order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NodeId(pub u64);

/// What a network carries, interned by the caller. An energy network uses one constant.
pub type Kind = u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Content {
    pub kind: Kind,
    pub amount: u64,
}

/// Every error leaves the networks as they were, except [`NetError::Internal`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetError {
    UnknownNode(NodeId),
    UnknownNetwork,
    NodeExists(NodeId),
    SelfLink(NodeId),
    /// The node cannot hold this much. The caller still has the content.
    OverCapacity(NodeId),
    /// The joined network could hold more than a `u64` counts.
    CapacityOverflow,
    /// Two different kinds would meet. Nothing is linked or moved.
    KindConflict(Kind, Kind),
    RepeatedPort(PortId),
    /// The port's node belongs to another network.
    ForeignPort(PortId),
    /// The port offers something without saying what it is.
    MissingKind(PortId),
    /// The network changed after the plan was made.
    StalePlan,
    /// A bug in this crate. Stop using these networks and rebuild them from saved shares.
    Internal,
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode(n) => write!(f, "node {} is not in any network", n.0),
            Self::UnknownNetwork => f.write_str("the network no longer exists"),
            Self::NodeExists(n) => write!(f, "node {} is already present", n.0),
            Self::SelfLink(n) => write!(f, "node {} cannot link to itself", n.0),
            Self::OverCapacity(n) => write!(f, "node {} cannot hold that much", n.0),
            Self::CapacityOverflow => f.write_str("the joined network would be too large"),
            Self::KindConflict(a, b) => write!(f, "kinds {a} and {b} must not mix"),
            Self::RepeatedPort(p) => write!(f, "port {}/{} is given twice", p.node.0, p.side),
            Self::ForeignPort(p) => {
                write!(f, "port {}/{} is on another network", p.node.0, p.side)
            }
            Self::MissingKind(p) => write!(f, "port {}/{} offers no kind", p.node.0, p.side),
            Self::StalePlan => f.write_str("the network changed after planning"),
            Self::Internal => f.write_str("the network state is inconsistent"),
        }
    }
}

impl Error for NetError {}
