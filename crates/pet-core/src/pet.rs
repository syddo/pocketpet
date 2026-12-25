//! Pet state and the rules that change it.
//!
//! Pure logic only: no graphics, no file I/O, and never reads the system
//! clock. Callers pass `now` (Unix seconds) and the local UTC offset in
//! seconds. One offset is used for a whole call, so a daylight-saving
//! transition inside an interval is not modelled.

use std::fmt;

use crate::species::{Species, MAX_STAT, MIN_STAT, STAT_SCALE};

/// How long a pet sitter stays, in seconds. A fixed rule, not a species rate.
pub const SITTER_DURATION_SECS: i64 = 14 * 24 * 60 * 60;

/// Local hour from which the pet is awake (inclusive).
const AWAKE_START_HOUR: u32 = 8;
/// Local hour from which the pet is asleep (inclusive).
const AWAKE_END_HOUR: u32 = 22;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Rehomed,
    Asleep,
    Sick,
    FullnessTooHigh,
    NotSick,
    SitterActive,
    SitterAlreadyActive,
    SitterNotActive,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Refusal::Rehomed => "the pet has been rehomed",
            Refusal::Asleep => "the pet is asleep",
            Refusal::Sick => "the pet is sick",
            Refusal::FullnessTooHigh => "fullness is too high",
            Refusal::NotSick => "the pet is not sick",
            Refusal::SitterActive => "the pet is with the sitter",
            Refusal::SitterAlreadyActive => "the sitter is already active",
            Refusal::SitterNotActive => "the sitter is not active",
        };
        f.write_str(text)
    }
}

impl std::error::Error for Refusal {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pet {
    species: Species,
    fullness: i32,
    happiness: i32,
    cleanliness: i32,
    health: i32,
    rehomed: bool,
    /// Unix seconds, as passed in by the caller, when the sitter started.
    sitter_started_at: Option<i64>,
    /// Unix seconds. Always advanced by whole 1-minute steps only, so
    /// leftover seconds are never simulated.
    last_simulated: i64,
}

/// The validated fields of a save, bundled so `Pet::from_saved` takes
/// one argument. Only `save::deserialize_pet` builds this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SavedPet {
    pub(crate) species: Species,
    pub(crate) fullness: i32,
    pub(crate) happiness: i32,
    pub(crate) cleanliness: i32,
    pub(crate) health: i32,
    pub(crate) rehomed: bool,
    pub(crate) sitter_started_at: Option<i64>,
    pub(crate) last_simulated: i64,
}

impl Pet {
    pub fn new(species: Species, now: i64) -> Self {
        Self {
            species,
            fullness: MAX_STAT,
            happiness: MAX_STAT,
            cleanliness: MAX_STAT,
            health: MAX_STAT,
            rehomed: false,
            sitter_started_at: None,
            // Floor to the whole minute: the first step starts here.
            last_simulated: now - now.rem_euclid(60),
        }
    }

    /// Rebuild a pet from validated save parts (`save::deserialize_pet`
    /// checks ranges and consistency before calling this).
    pub(crate) fn from_saved(parts: SavedPet) -> Self {
        Self {
            species: parts.species,
            fullness: parts.fullness,
            happiness: parts.happiness,
            cleanliness: parts.cleanliness,
            health: parts.health,
            rehomed: parts.rehomed,
            sitter_started_at: parts.sitter_started_at,
            last_simulated: parts.last_simulated,
        }
    }

    pub fn species(&self) -> Species {
        self.species
    }

    pub fn fullness(&self) -> i32 {
        self.fullness
    }

    pub fn happiness(&self) -> i32 {
        self.happiness
    }

    pub fn cleanliness(&self) -> i32 {
        self.cleanliness
    }

    pub fn health(&self) -> i32 {
        self.health
    }

    pub fn is_rehomed(&self) -> bool {
        self.rehomed
    }

    pub fn last_simulated(&self) -> i64 {
        self.last_simulated
    }

    pub fn sitter_started_at(&self) -> Option<i64> {
        self.sitter_started_at
    }

    pub fn is_sitter_active(&self) -> bool {
        self.sitter_started_at.is_some()
    }

    pub fn sitter_expires_at(&self) -> Option<i64> {
        self.sitter_started_at
            .map(|started| started.saturating_add(SITTER_DURATION_SECS))
    }

    pub fn is_hungry(&self) -> bool {
        self.fullness < self.species.hungry_below
    }

    pub fn is_dirty(&self) -> bool {
        self.cleanliness < self.species.dirty_below
    }

    pub fn is_sad(&self) -> bool {
        self.happiness < self.species.sad_below
    }

    pub fn is_sick(&self) -> bool {
        self.health < self.species.sick_below
    }

    /// Whether local time at `now` (with `utc_offset_seconds` east of UTC)
    /// is awake time: at/after 08:00 and before 22:00.
    pub fn is_awake_at(now: i64, utc_offset_seconds: i32) -> bool {
        let hour = local_hour(now, utc_offset_seconds);
        (AWAKE_START_HOUR..AWAKE_END_HOUR).contains(&hour)
    }

    pub fn is_asleep_at(now: i64, utc_offset_seconds: i32) -> bool {
        !Self::is_awake_at(now, utc_offset_seconds)
    }

    /// Simulate whole 1-minute steps from `last_simulated` up to `now`.
    ///
    /// `last_simulated` moves only by the whole steps simulated; leftover
    /// seconds under a minute are not simulated. A `now` before
    /// `last_simulated` simulates nothing and rewinds `last_simulated` to
    /// `now` (SPEC section 4: a backwards clock, e.g. after loading a save,
    /// is not corruption). A `now` equal to `last_simulated` is a no-op.
    /// While a sitter is active, steps are frozen; a step starting at or
    /// after the sitter expiry simulates normally again. If
    /// `last_simulated` lands exactly on the expiry, the sitter ends there
    /// even though no step starts at the expiry yet.
    pub fn advance_to(&mut self, now: i64, utc_offset_seconds: i32) {
        if now < self.last_simulated {
            self.last_simulated = now;
            return;
        }
        if now == self.last_simulated {
            return;
        }
        let whole_minutes = (now - self.last_simulated) / 60;
        for _ in 0..whole_minutes {
            let step_start = self.last_simulated;
            self.step_minute(step_start, utc_offset_seconds);
            self.last_simulated += 60;
        }
        if let Some(started) = self.sitter_started_at {
            if self.last_simulated >= started.saturating_add(SITTER_DURATION_SECS) {
                self.sitter_started_at = None;
            }
        }
    }

    fn step_minute(&mut self, step_start: i64, utc_offset_seconds: i32) {
        if self.rehomed {
            return;
        }
        if let Some(started) = self.sitter_started_at {
            if step_start < started.saturating_add(SITTER_DURATION_SECS) {
                // Frozen: the caller still advances `last_simulated`.
                return;
            }
            self.sitter_started_at = None;
        }

        let awake = Self::is_awake_at(step_start, utc_offset_seconds);
        self.fullness = clamp_stat(
            self.fullness
                + Species::per_minute(if awake {
                    self.species.fullness_awake_per_hour
                } else {
                    self.species.fullness_asleep_per_hour
                }),
        );
        self.happiness = clamp_stat(
            self.happiness
                + Species::per_minute(if awake {
                    self.species.happiness_awake_per_hour
                } else {
                    self.species.happiness_asleep_per_hour
                }),
        );
        self.cleanliness = clamp_stat(
            self.cleanliness
                + Species::per_minute(if awake {
                    self.species.cleanliness_awake_per_hour
                } else {
                    self.species.cleanliness_asleep_per_hour
                }),
        );

        let mut health_delta = 0;
        if self.fullness == MIN_STAT {
            health_delta += Species::per_minute(self.species.health_low_fullness_per_hour);
        }
        if self.cleanliness == MIN_STAT {
            health_delta += Species::per_minute(self.species.health_low_cleanliness_per_hour);
        }
        if self.fullness > self.species.healthy_above
            && self.cleanliness > self.species.healthy_above
        {
            health_delta += Species::per_minute(self.species.health_healthy_per_hour);
        }
        self.health = clamp_stat(self.health + health_delta);
        if self.health == MIN_STAT {
            self.rehomed = true;
        }
    }

    fn refuse_if_rehomed_or_sitter(&self) -> Result<(), Refusal> {
        if self.rehomed {
            return Err(Refusal::Rehomed);
        }
        if self.sitter_started_at.is_some() {
            return Err(Refusal::SitterActive);
        }
        Ok(())
    }

    /// Catch up first, then refuse when asleep or fullness is too high.
    pub fn feed(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        self.advance_to(now, utc_offset_seconds);
        self.refuse_if_rehomed_or_sitter()?;
        if Self::is_asleep_at(now, utc_offset_seconds) {
            return Err(Refusal::Asleep);
        }
        if self.fullness > self.species.feed_refused_above {
            return Err(Refusal::FullnessTooHigh);
        }
        self.fullness = clamp_stat(self.fullness + 30 * STAT_SCALE);
        Ok(())
    }

    /// Catch up first, then refuse when asleep or sick.
    pub fn play(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        self.advance_to(now, utc_offset_seconds);
        self.refuse_if_rehomed_or_sitter()?;
        if Self::is_asleep_at(now, utc_offset_seconds) {
            return Err(Refusal::Asleep);
        }
        if self.is_sick() {
            return Err(Refusal::Sick);
        }
        self.happiness = clamp_stat(self.happiness + 20 * STAT_SCALE);
        self.fullness = clamp_stat(self.fullness - 5 * STAT_SCALE);
        Ok(())
    }

    /// Catch up first, then refuse only when rehomed or with the sitter.
    pub fn clean(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        self.advance_to(now, utc_offset_seconds);
        self.refuse_if_rehomed_or_sitter()?;
        self.cleanliness = MAX_STAT;
        Ok(())
    }

    /// Catch up first, then refuse when not sick.
    pub fn medicine(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        self.advance_to(now, utc_offset_seconds);
        self.refuse_if_rehomed_or_sitter()?;
        if !self.is_sick() {
            return Err(Refusal::NotSick);
        }
        self.health = clamp_stat(self.health + 30 * STAT_SCALE);
        Ok(())
    }

    /// Catch up first, then refuse when rehomed, already active, or sick.
    pub fn start_sitter(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        self.advance_to(now, utc_offset_seconds);
        if self.rehomed {
            return Err(Refusal::Rehomed);
        }
        if self.sitter_started_at.is_some() {
            return Err(Refusal::SitterAlreadyActive);
        }
        if self.is_sick() {
            return Err(Refusal::Sick);
        }
        self.sitter_started_at = Some(now);
        Ok(())
    }

    /// Catch up first, then end sitter mode. Frozen time is never
    /// replayed: after this call, simulation resumes from `now` (or from
    /// the expiry moment, if the catch-up already passed it).
    pub fn end_sitter(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        let was_active = self.sitter_started_at.is_some();
        self.advance_to(now, utc_offset_seconds);
        if was_active {
            self.sitter_started_at = None;
            Ok(())
        } else {
            Err(Refusal::SitterNotActive)
        }
    }
}

fn local_hour(now: i64, utc_offset_seconds: i32) -> u32 {
    now.saturating_add(utc_offset_seconds as i64)
        .div_euclid(3600)
        .rem_euclid(24) as u32
}

fn clamp_stat(value: i32) -> i32 {
    value.clamp(MIN_STAT, MAX_STAT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::DOG;

    /// 2026-01-01 08:00:00 UTC.
    const T_08: i64 = 1_767_254_400;
    const HOUR: i64 = 3600;
    const DAY: i64 = 86_400;

    fn dog() -> Pet {
        Pet::new(DOG, T_08)
    }

    fn pts(points: i32) -> i32 {
        points * STAT_SCALE
    }

    fn assert_stats(pet: &Pet, fullness: i32, happiness: i32, cleanliness: i32, health: i32) {
        assert_eq!(pet.fullness(), fullness, "fullness");
        assert_eq!(pet.happiness(), happiness, "happiness");
        assert_eq!(pet.cleanliness(), cleanliness, "cleanliness");
        assert_eq!(pet.health(), health, "health");
    }

    #[test]
    fn new_pet_starts_at_100_and_floors_last_simulated_to_the_minute() {
        let pet = Pet::new(DOG, T_08 + 30);
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);
        assert_eq!(pet.last_simulated(), T_08);
        assert!(!pet.is_rehomed());
        assert!(!pet.is_sitter_active());
        assert_eq!(pet.species().id, "dog");
    }

    #[test]
    fn sleep_boundaries_use_the_local_hour() {
        assert!(Pet::is_awake_at(T_08, 0));
        assert!(Pet::is_asleep_at(T_08 - 60, 0)); // 07:59
        assert!(Pet::is_awake_at(T_08 + 13 * HOUR + 59 * 60, 0)); // 21:59
        assert!(Pet::is_asleep_at(T_08 + 14 * HOUR, 0)); // 22:00
        assert!(Pet::is_asleep_at(T_08 - HOUR, 0)); // 07:00
                                                    // The offset shifts the local hour: 07:00 UTC is 08:00 at +01:00.
        assert!(Pet::is_awake_at(T_08 - HOUR, 3600));
        // 21:00 UTC is 22:00 at +01:00.
        assert!(Pet::is_asleep_at(T_08 + 13 * HOUR, 3600));
    }

    #[test]
    fn each_minute_step_is_judged_by_its_start_time() {
        // A step starting at 21:59 decays at the awake rate.
        let mut pet = Pet::new(DOG, T_08 + 13 * HOUR + 59 * 60);
        pet.advance_to(T_08 + 14 * HOUR, 0);
        assert_eq!(pet.fullness(), MAX_STAT - 16);

        // A step starting at 22:00 decays at the asleep rate.
        let mut pet = Pet::new(DOG, T_08 + 14 * HOUR);
        pet.advance_to(T_08 + 14 * HOUR + 60, 0);
        assert_eq!(pet.fullness(), MAX_STAT - 4);

        // A step starting at 07:59 decays at the asleep rate.
        let mut pet = Pet::new(DOG, T_08 - 60);
        pet.advance_to(T_08, 0);
        assert_eq!(pet.fullness(), MAX_STAT - 4);

        // A step starting at 08:00 decays at the awake rate.
        let mut pet = dog();
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.fullness(), MAX_STAT - 16);
        assert_eq!(pet.happiness(), MAX_STAT - 10);
        assert_eq!(pet.cleanliness(), MAX_STAT - 8);
    }

    #[test]
    fn one_awake_hour_and_one_asleep_hour() {
        let mut pet = dog();
        pet.advance_to(T_08 + HOUR, 0);
        assert_stats(&pet, pts(92), pts(95), pts(96), MAX_STAT);

        let mut pet = Pet::new(DOG, T_08 + 14 * HOUR); // 22:00
        pet.advance_to(T_08 + 15 * HOUR, 0);
        assert_stats(&pet, pts(98), MAX_STAT, MAX_STAT, MAX_STAT);
    }

    #[test]
    fn health_change_comes_from_the_stats_after_the_minute_decays() {
        let mut pet = dog();
        pet.fullness = MIN_STAT;
        pet.cleanliness = pts(50);
        pet.health = pts(50);
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), pts(50) - 3); // -1.5/hour

        let mut pet = dog();
        pet.fullness = pts(50);
        pet.cleanliness = MIN_STAT;
        pet.health = pts(50);
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), pts(50) - 1); // -0.5/hour

        let mut pet = dog();
        pet.fullness = MIN_STAT;
        pet.cleanliness = MIN_STAT;
        pet.health = pts(50);
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), pts(50) - 4); // both penalties

        let mut pet = dog();
        pet.fullness = pts(31);
        pet.cleanliness = pts(31);
        pet.health = pts(50);
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), pts(50) + 4); // +2/hour

        // Exactly 30 is not above 30, so no healthy gain.
        let mut pet = dog();
        pet.fullness = pts(30);
        pet.cleanliness = pts(30);
        pet.health = pts(50);
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), pts(50));
    }

    #[test]
    fn health_is_clamped_and_zero_health_rehomes_permanently() {
        let mut pet = dog();
        pet.fullness = MIN_STAT;
        pet.cleanliness = MIN_STAT;
        pet.health = 2;
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), MIN_STAT);
        assert!(pet.is_rehomed());

        // Further simulation leaves a rehomed pet unchanged, apart from
        // `last_simulated` moving by whole steps.
        let snapshot = pet.clone();
        pet.advance_to(T_08 + 2 * HOUR, 0);
        assert_eq!(pet.fullness(), snapshot.fullness());
        assert_eq!(pet.health(), MIN_STAT);
        assert_eq!(pet.last_simulated(), T_08 + 2 * HOUR);
    }

    #[test]
    fn derived_states_use_strict_thresholds() {
        let mut pet = dog();
        pet.fullness = pts(29);
        assert!(pet.is_hungry());
        pet.fullness = pts(30);
        assert!(!pet.is_hungry());
        pet.cleanliness = pts(29);
        assert!(pet.is_dirty());
        pet.happiness = pts(29);
        assert!(pet.is_sad());
        pet.health = pts(49);
        assert!(pet.is_sick());
        pet.health = pts(50);
        assert!(!pet.is_sick());
    }

    #[test]
    fn advance_only_moves_last_simulated_by_whole_minutes() {
        let mut pet = dog();
        pet.advance_to(T_08 + 30, 0);
        assert_eq!(pet.last_simulated(), T_08);
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);

        pet.advance_to(T_08 + 90, 0);
        assert_eq!(pet.last_simulated(), T_08 + 60);
        assert_eq!(pet.fullness(), MAX_STAT - 16);

        pet.advance_to(T_08 + 119, 0);
        assert_eq!(pet.last_simulated(), T_08 + 60);
        pet.advance_to(T_08 + 120, 0);
        assert_eq!(pet.last_simulated(), T_08 + 120);
        assert_eq!(pet.fullness(), MAX_STAT - 32);
    }

    #[test]
    fn backwards_clock_simulates_nothing_and_rewinds_last_simulated() {
        let mut pet = dog();
        pet.advance_to(T_08 - HOUR, 0);
        assert_eq!(pet.last_simulated(), T_08 - HOUR);
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);

        pet.advance_to(T_08 + HOUR, 0);
        let snapshot = pet.clone();
        pet.advance_to(T_08, 0);
        // Stats are untouched; only `last_simulated` rewound.
        assert_eq!(pet.last_simulated(), T_08);
        assert_stats(
            &pet,
            snapshot.fullness(),
            snapshot.happiness(),
            snapshot.cleanliness(),
            snapshot.health(),
        );
        // Re-advancing replays from the rewound pointer: the next minute
        // decays once more from the already-decayed stats, per SPEC §4's
        // literal "apply no change and set last_simulated to now".
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.fullness(), snapshot.fullness() - 16);
    }

    #[test]
    fn backwards_clock_before_sitter_start_keeps_sitter_frozen() {
        let mut pet = dog();
        // Starting the sitter advances first: one awake hour decays.
        assert_eq!(pet.start_sitter(T_08 + HOUR, 0), Ok(()));
        let frozen = pet.clone();
        pet.advance_to(T_08 + 2 * HOUR, 0);
        assert_eq!(pet.last_simulated(), T_08 + 2 * HOUR);
        assert_eq!(pet.fullness(), frozen.fullness());
        // Clock goes back before the sitter even started: not corrupt,
        // nothing simulates, and the sitter stays active.
        pet.advance_to(T_08, 0);
        assert_eq!(pet.last_simulated(), T_08);
        assert!(pet.is_sitter_active());
        assert_eq!(pet.fullness(), frozen.fullness());
        // Steps from before the start are still inside the frozen window
        // (every step starts before the expiry), so stats stay frozen.
        pet.advance_to(T_08 + 3 * HOUR, 0);
        assert!(pet.is_sitter_active());
        assert_eq!(pet.fullness(), frozen.fullness());
        assert_eq!(pet.happiness(), frozen.happiness());
        assert_eq!(pet.cleanliness(), frozen.cleanliness());
        assert_eq!(pet.health(), frozen.health());
    }

    #[test]
    fn second_by_second_advance_matches_one_big_advance() {
        let end = T_08 + 36 * HOUR + 30;
        let mut stepwise = dog();
        for now in (T_08 + 1)..=end {
            stepwise.advance_to(now, 0);
        }
        let mut big = dog();
        big.advance_to(end, 0);
        assert_eq!(stepwise, big);
    }

    #[test]
    fn reference_case_uncared_for_pet() {
        let mut pet = dog();
        pet.advance_to(T_08 + 8 * HOUR, 0);
        assert!(!pet.is_hungry());
        pet.advance_to(T_08 + 9 * HOUR, 0);
        assert!(pet.is_hungry(), "hungry at about 9 hours");

        pet.advance_to(T_08 + 40 * HOUR, 0);
        assert!(!pet.is_sick());
        pet.advance_to(T_08 + 46 * HOUR, 0);
        assert!(pet.is_sick(), "sick between 40 and 46 hours");

        pet.advance_to(T_08 + 65 * HOUR, 0);
        assert!(!pet.is_rehomed());
        pet.advance_to(T_08 + 72 * HOUR, 0);
        assert!(pet.is_rehomed(), "rehomed between 65 and 72 hours");
    }

    #[test]
    fn feed_play_clean_and_medicine_apply_their_effects() {
        let mut pet = dog();
        pet.fullness = pts(50);
        assert_eq!(pet.feed(T_08, 0), Ok(()));
        assert_eq!(pet.fullness(), pts(80));

        let mut pet = dog();
        pet.happiness = pts(50);
        pet.fullness = pts(50);
        assert_eq!(pet.play(T_08, 0), Ok(()));
        assert_stats(&pet, pts(45), pts(70), MAX_STAT, MAX_STAT);

        let mut pet = dog();
        pet.cleanliness = pts(10);
        assert_eq!(pet.clean(T_08, 0), Ok(()));
        assert_eq!(pet.cleanliness(), MAX_STAT);

        let mut pet = dog();
        pet.health = pts(40);
        assert_eq!(pet.medicine(T_08, 0), Ok(()));
        assert_eq!(pet.health(), pts(70));
    }

    #[test]
    fn action_effects_are_clamped() {
        let mut pet = dog();
        pet.fullness = pts(85);
        assert_eq!(pet.feed(T_08, 0), Ok(()));
        assert_eq!(pet.fullness(), MAX_STAT);

        let mut pet = dog();
        pet.happiness = pts(95);
        pet.fullness = pts(3);
        assert_eq!(pet.play(T_08, 0), Ok(()));
        assert_stats(&pet, MIN_STAT, MAX_STAT, MAX_STAT, MAX_STAT);

        // Medicine cannot clamp through the public action: it only
        // succeeds below 50, so +30 stays below 100. The clamp in the
        // action is defensive only.
        let mut pet = dog();
        pet.health = pts(49);
        assert_eq!(pet.medicine(T_08, 0), Ok(()));
        assert_eq!(pet.health(), pts(79));
    }

    #[test]
    fn feed_is_refused_asleep_or_above_90_and_allowed_at_90() {
        let mut pet = Pet::new(DOG, T_08 + 14 * HOUR); // 22:00
        assert_eq!(pet.feed(T_08 + 14 * HOUR, 0), Err(Refusal::Asleep));
        assert_eq!(pet.fullness(), MAX_STAT);

        let mut pet = dog();
        pet.fullness = pts(91);
        assert_eq!(pet.feed(T_08, 0), Err(Refusal::FullnessTooHigh));
        assert_eq!(pet.fullness(), pts(91));

        let mut pet = dog();
        pet.fullness = pts(90);
        assert_eq!(pet.feed(T_08, 0), Ok(()));
        assert_eq!(pet.fullness(), MAX_STAT);
    }

    #[test]
    fn play_is_refused_asleep_or_when_sick() {
        let mut pet = Pet::new(DOG, T_08 - 60); // 07:59
        assert_eq!(pet.play(T_08 - 60, 0), Err(Refusal::Asleep));

        let mut pet = dog();
        pet.health = pts(49);
        assert_eq!(pet.play(T_08, 0), Err(Refusal::Sick));
        assert_eq!(pet.happiness(), MAX_STAT);
    }

    #[test]
    fn medicine_is_refused_when_not_sick() {
        let mut pet = dog();
        pet.health = pts(50);
        assert_eq!(pet.medicine(T_08, 0), Err(Refusal::NotSick));
        assert_eq!(pet.health(), pts(50));
    }

    #[test]
    fn every_action_is_refused_when_rehomed() {
        let mut pet = dog();
        pet.rehomed = true;
        assert_eq!(pet.feed(T_08, 0), Err(Refusal::Rehomed));
        assert_eq!(pet.play(T_08, 0), Err(Refusal::Rehomed));
        assert_eq!(pet.clean(T_08, 0), Err(Refusal::Rehomed));
        assert_eq!(pet.medicine(T_08, 0), Err(Refusal::Rehomed));
    }

    #[test]
    fn actions_advance_before_checking() {
        // One hour of decay takes fullness from 100 to 92, so Feed is
        // refused, but the decay has still happened.
        let mut pet = dog();
        assert_eq!(pet.feed(T_08 + HOUR, 0), Err(Refusal::FullnessTooHigh));
        assert_eq!(pet.fullness(), pts(92));
        assert_eq!(pet.last_simulated(), T_08 + HOUR);

        // A Feed that succeeds after catching up uses the decayed value.
        let mut pet = dog();
        pet.fullness = pts(60);
        assert_eq!(pet.feed(T_08 + HOUR, 0), Ok(()));
        assert_eq!(pet.fullness(), pts(82)); // 60 - 8, then + 30
    }

    #[test]
    fn start_sitter_advances_first_and_refuses_when_sick_rehomed_or_active() {
        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08 + HOUR, 0), Ok(()));
        assert_eq!(pet.fullness(), pts(92));
        assert_eq!(pet.sitter_started_at(), Some(T_08 + HOUR));

        let mut pet = dog();
        pet.health = pts(40);
        assert_eq!(pet.start_sitter(T_08, 0), Err(Refusal::Sick));
        assert!(!pet.is_sitter_active());

        let mut pet = dog();
        pet.rehomed = true;
        assert_eq!(pet.start_sitter(T_08, 0), Err(Refusal::Rehomed));
        assert!(!pet.is_sitter_active());

        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        assert_eq!(
            pet.start_sitter(T_08 + HOUR, 0),
            Err(Refusal::SitterAlreadyActive)
        );
        assert_eq!(pet.sitter_started_at(), Some(T_08));
    }

    #[test]
    fn sitter_freezes_stats_and_refuses_all_care_actions() {
        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        pet.advance_to(T_08 + DAY, 0);
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);
        assert_eq!(pet.last_simulated(), T_08 + DAY);
        assert!(pet.is_sitter_active());

        assert_eq!(pet.feed(T_08 + DAY, 0), Err(Refusal::SitterActive));
        assert_eq!(pet.play(T_08 + DAY, 0), Err(Refusal::SitterActive));
        assert_eq!(pet.clean(T_08 + DAY, 0), Err(Refusal::SitterActive));
        assert_eq!(pet.medicine(T_08 + DAY, 0), Err(Refusal::SitterActive));
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);
    }

    #[test]
    fn end_sitter_resumes_from_now_and_never_replays_frozen_time() {
        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        assert_eq!(pet.end_sitter(T_08 + 48 * HOUR, 0), Ok(()));
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);
        assert_eq!(pet.last_simulated(), T_08 + 48 * HOUR);
        assert!(!pet.is_sitter_active());

        // Only the hour after ending decays.
        pet.advance_to(T_08 + 49 * HOUR, 0);
        assert_stats(&pet, pts(92), pts(95), pts(96), MAX_STAT);

        assert_eq!(dog().end_sitter(T_08, 0), Err(Refusal::SitterNotActive));
    }

    #[test]
    fn sitter_expires_exactly_after_14_days() {
        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        pet.advance_to(T_08 + 14 * DAY - 60, 0);
        assert!(pet.is_sitter_active());
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);

        pet.advance_to(T_08 + 14 * DAY, 0);
        assert!(!pet.is_sitter_active());
        // No step has started at or after the expiry yet.
        assert_stats(&pet, MAX_STAT, MAX_STAT, MAX_STAT, MAX_STAT);

        pet.advance_to(T_08 + 14 * DAY + HOUR, 0);
        assert_stats(&pet, pts(92), pts(95), pts(96), MAX_STAT);
    }

    #[test]
    fn fourteen_day_expiry_inside_one_catch_up_resumes_from_the_expiry() {
        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        pet.advance_to(T_08 + 14 * DAY + DAY, 0);
        assert!(!pet.is_sitter_active());

        // The frozen 14 days are skipped, so the stats equal a pet that
        // simply simulated the final 24 hours from the same hour. Only
        // `last_simulated` differs, by exactly the frozen 14 days.
        let mut expected = dog();
        expected.advance_to(T_08 + DAY, 0);
        assert_stats(
            &pet,
            expected.fullness(),
            expected.happiness(),
            expected.cleanliness(),
            expected.health(),
        );
        assert_eq!(pet.last_simulated(), T_08 + 15 * DAY);
        assert_eq!(expected.last_simulated(), T_08 + DAY);
    }

    #[test]
    fn end_sitter_past_the_expiry_uses_the_expiry_not_the_frozen_start() {
        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        assert_eq!(pet.end_sitter(T_08 + 14 * DAY + HOUR, 0), Ok(()));
        assert!(!pet.is_sitter_active());
        // Only the hour after the expiry simulated.
        assert_stats(&pet, pts(92), pts(95), pts(96), MAX_STAT);
    }

    #[test]
    fn second_by_second_sitter_advance_matches_one_big_advance() {
        let end = T_08 + 2 * DAY;
        let mut stepwise = dog();
        assert_eq!(stepwise.start_sitter(T_08, 0), Ok(()));
        for now in (T_08 + 1)..=end {
            stepwise.advance_to(now, 0);
        }
        let mut big = dog();
        assert_eq!(big.start_sitter(T_08, 0), Ok(()));
        big.advance_to(end, 0);
        assert_eq!(stepwise, big);
    }

    #[test]
    fn off_minute_sitter_expiry_matches_second_by_second_and_big_advance() {
        // The sitter starts 30 seconds into a minute, so both the start
        // and the expiry fall off the whole-minute `last_simulated` grid.
        const START: i64 = T_08 + 30;
        const END: i64 = START + SITTER_DURATION_SECS + 2 * HOUR + 30;

        let mut stepwise = dog();
        assert_eq!(stepwise.start_sitter(START, 0), Ok(()));
        assert_eq!(stepwise.sitter_started_at(), Some(START));
        assert_eq!(
            stepwise.sitter_expires_at(),
            Some(START + SITTER_DURATION_SECS)
        );
        // Starting off-minute simulated no whole step.
        assert_eq!(stepwise.last_simulated(), T_08);
        for now in (START + 1)..=END {
            stepwise.advance_to(now, 0);
        }

        let mut big = dog();
        assert_eq!(big.start_sitter(START, 0), Ok(()));
        assert_eq!(big.sitter_started_at(), Some(START));
        assert_eq!(big.last_simulated(), T_08);
        big.advance_to(END, 0);

        // Whole-pet equality covers every stat and `last_simulated`;
        // assert them explicitly too. The first step starting at or
        // after the off-minute expiry is at START's minute + 60, so
        // exactly 120 awake minutes simulate after the frozen period.
        assert_eq!(stepwise, big);
        assert_eq!(stepwise.last_simulated(), END);
        assert_eq!(big.last_simulated(), END);
        assert!(!stepwise.is_sitter_active());
        assert!(!big.is_sitter_active());
        assert_stats(&stepwise, pts(84), pts(90), pts(92), MAX_STAT);
        assert_stats(&big, pts(84), pts(90), pts(92), MAX_STAT);
    }
}
