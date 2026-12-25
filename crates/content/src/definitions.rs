//! The types of the generated tables. Ids are full, such as `underforge:bench`. Time is in ticks,
//! 20 to a second. The generator has already checked every limit named here.

/// A block that a Horizon file defines. The game reads the rest of that file itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Block {
    pub id: &'static str,
    /// Whether it has an item, which then has the same id.
    pub item: bool,
}

/// A block where recipes are worked. Its id is the block's id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Machine {
    pub id: &'static str,
    /// A fixture of the start room.
    pub in_room: bool,
    /// Without slots, work takes from and gives to the acting player.
    pub slots: Option<Slots>,
    /// Without energy, a player does the work.
    pub energy: Option<Energy>,
    pub sides: Sides,
    /// The name of a function registered in Rust.
    pub behaviour: Option<&'static str>,
}

/// Numbers of slots, 1 to 9 each.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slots {
    pub input: u8,
    pub output: u8,
}

/// `per_tick` is at least 1, and `capacity` is at least 20 times that and fits in an `i32`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Energy {
    pub capacity: u32,
    pub per_tick: u32,
}

/// What reaches each side, as seen by somebody who looks at the front.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sides {
    pub front: Side,
    pub back: Side,
    pub left: Side,
    pub right: Side,
    pub top: Side,
    pub bottom: Side,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    None,
    Input,
    Output,
    Energy,
}

/// Makes items over time or on a stroke.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Source {
    pub id: &'static str,
    /// The block that works as this source.
    pub mount: &'static str,
    pub place: Place,
    /// The product of one period.
    pub gives: Stack,
    pub work: Work,
    /// 1 to 1,728,000 ticks for one product, before `loud_period` and a crowded site.
    pub period: u32,
    pub hum: Hum,
    /// Multiplies `period` in loud rock.
    pub loud_period: Fraction,
    /// Least distance from the start room, in blocks.
    pub min_distance: u16,
    /// Items a player must also have to use it. Only the reachability check reads this.
    pub needs: &'static [&'static str],
}

impl Source {
    /// Ticks for one product when the site holds `mounts` mounts. `site_full` comes from [`Rules`].
    /// `None` if `site_full` is 0 or the result does not fit.
    pub fn period_at(&self, mounts: u32, loud: bool, site_full: u32) -> Option<u64> {
        let (num, den) = match loud {
            true => (self.loud_period.num, self.loud_period.den),
            false => (1, 1),
        };
        let long = u128::from(self.period) * u128::from(mounts.max(site_full)) * u128::from(num);
        let ticks = long.checked_div(u128::from(den) * u128::from(site_full))?;
        ticks.try_into().ok()
    }
}

/// Progress towards a product after its period changes, rounded down. Count finished products
/// first, so that `elapsed` is below `old_period`. `None` if `old_period` is 0 or the result does
/// not fit.
pub fn carry_progress(elapsed: u64, old_period: u64, new_period: u64) -> Option<u64> {
    // In `u64` this product can overflow at a large site.
    let long = u128::from(elapsed) * u128::from(new_period);
    long.checked_div(old_period.into())?.try_into().ok()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    /// On any cut face.
    Face,
    /// Fixed in the start room.
    Room,
}

/// `count` is 1 to 99 and never more than the item's stack size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stack {
    pub id: &'static str,
    pub count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Work {
    /// Works by itself until it holds `holds` items. Sources with the same `site` share a site.
    Timed { holds: u16, site: &'static str },
    /// Worked by a player with an empty hand.
    Stroke,
}

/// The rock in which a source works.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hum {
    /// Both loud and still rock.
    Any,
    Loud,
    Still,
}

/// Both parts are 1 to 100.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fraction {
    pub num: u8,
    pub den: u8,
}

/// An item with a use in the world. Its id is the item's id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tool {
    pub id: &'static str,
    /// Time to cut one block. Without it the tool is only a station.
    pub cut_ticks: Option<u32>,
    /// How it opens a braced bay.
    pub bay: Option<BayCut>,
    /// Beats that it can gather and spend.
    pub charge: Option<Charge>,
}

/// One use opens one line of a bay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BayCut {
    pub line: BayLine,
    /// The block that drives it from its place. Without one, the player touches both braces.
    pub block: Option<&'static str>,
    /// Time at `block` for one line. 0 without a block.
    pub ticks: u32,
    /// Never more than `charge` holds.
    pub beats: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BayLine {
    Row,
    Strip,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Charge {
    /// Time against rock for one gain.
    pub ticks: u32,
    pub gain: u32,
    pub holds: u32,
}

/// Only blocks of the same medium share a network.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Medium {
    Power,
    Dew,
    Brine,
}

/// A block in a network. Its id is the block's id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Power {
    pub id: &'static str,
    pub medium: Medium,
    pub work: PowerWork,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerWork {
    /// 1 to 1,000,000 units in a tick, at a site that is not crowded.
    Make {
        per_tick: u32,
    },
    Carry,
    /// 1 to 2,147,483,647 units.
    Hold {
        capacity: u32,
    },
}

/// Distances are in blocks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rules {
    /// Time to cut one block with an empty hand.
    pub cut_bare: u32,
    pub site_radius: u32,
    /// Mounts that a site carries at full speed.
    pub site_full: u32,
    pub hum_radius: u32,
    /// How long one stroke keeps the rock loud.
    pub hum_time: u32,
    /// How far from a bay the block that drives a tool may stand.
    pub bay_reach: u32,
}
