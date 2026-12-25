//! Species definitions: every rate and threshold lives here, in one
//! struct per species, rather than being scattered through the rules.
//!
//! Stats are fixed-point integers. [`STAT_SCALE`] units make one point on
//! the 0..=100 scale, so a full stat is [`MAX_STAT`] units. The scale is
//! 120 because every per-hour rate is a whole number of half-points, and
//! 120 is divisible by both 2 and 60: each rate therefore converts to an
//! exact whole number of units per minute, with nothing rounded away.

/// Fixed-point units per stat point.
pub const STAT_SCALE: i32 = 120;

/// The lowest possible stat value.
pub const MIN_STAT: i32 = 0;

/// The highest possible stat value (100 points).
pub const MAX_STAT: i32 = STAT_SCALE * 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Species {
    /// Sprite folder name: `assets/<id>/`.
    pub id: &'static str,
    // Rates are fixed-point units per hour; negative values decay the stat.
    pub fullness_awake_per_hour: i32,
    pub fullness_asleep_per_hour: i32,
    pub happiness_awake_per_hour: i32,
    pub happiness_asleep_per_hour: i32,
    pub cleanliness_awake_per_hour: i32,
    pub cleanliness_asleep_per_hour: i32,
    /// Health change per hour while fullness is 0.
    pub health_low_fullness_per_hour: i32,
    /// Health change per hour while cleanliness is 0.
    pub health_low_cleanliness_per_hour: i32,
    /// Health change per hour while fullness and cleanliness are both
    /// above `healthy_above`.
    pub health_healthy_per_hour: i32,
    pub hungry_below: i32,
    pub dirty_below: i32,
    pub sad_below: i32,
    pub sick_below: i32,
    /// Fullness and cleanliness must both be strictly above this for the
    /// healthy health gain.
    pub healthy_above: i32,
    /// Feed is refused when fullness is strictly above this.
    pub feed_refused_above: i32,
}

impl Species {
    /// Convert a per-hour rate to the exact number of fixed-point units
    /// for one minute.
    pub(crate) fn per_minute(rate_per_hour: i32) -> i32 {
        debug_assert_eq!(rate_per_hour % 60, 0);
        rate_per_hour / 60
    }
}

pub const DOG: Species = Species {
    id: "dog",
    fullness_awake_per_hour: -8 * STAT_SCALE,
    fullness_asleep_per_hour: -2 * STAT_SCALE,
    happiness_awake_per_hour: -5 * STAT_SCALE,
    happiness_asleep_per_hour: 0,
    cleanliness_awake_per_hour: -4 * STAT_SCALE,
    cleanliness_asleep_per_hour: 0,
    health_low_fullness_per_hour: -(3 * STAT_SCALE / 2),
    health_low_cleanliness_per_hour: -(STAT_SCALE / 2),
    health_healthy_per_hour: 2 * STAT_SCALE,
    hungry_below: 30 * STAT_SCALE,
    dirty_below: 30 * STAT_SCALE,
    sad_below: 30 * STAT_SCALE,
    sick_below: 50 * STAT_SCALE,
    healthy_above: 30 * STAT_SCALE,
    feed_refused_above: 90 * STAT_SCALE,
};
