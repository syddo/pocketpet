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
/// First minute of the awake window (08:00) and its length in minutes.
const AWAKE_START_MINUTE: i64 = 8 * 60;
const AWAKE_END_MINUTE: i64 = 22 * 60;
/// Minutes per third of the awake window: 840 / 3 = 280.
const THIRD_MINUTES: i64 = (AWAKE_END_MINUTE - AWAKE_START_MINUTE) / 3;
/// How long a call lasts, in seconds.
pub const CALL_DURATION_SECS: i64 = 15 * 60;
/// Maximum calls started per local day.
pub const MAX_CALLS_PER_DAY: u32 = 3;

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

/// What a successful `Pet::train` did. A refusal is still an `Err(Refusal)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrainOutcome {
    /// A call was active: it earned a training point and ended.
    AnsweredCall,
    /// No call was active (including when the pet is sick but awake):
    /// happiness fell by 5 and the pet is confused.
    NotCalling,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pet {
    species: Species,
    fullness: i32,
    happiness: i32,
    cleanliness: i32,
    health: i32,
    /// Unix seconds, floored to the whole minute, when the pet was
    /// welcomed; `None` only for pets migrated from a version 1 or 2
    /// save, whose arrival time was never stored.
    arrived_at: Option<i64>,
    /// Unix seconds at which health dropped to 0 (`step_start + 60` of
    /// that minute step). `Some` iff the pet is rehomed; set once and
    /// never moved afterwards.
    rehomed_at: Option<i64>,
    /// Unix seconds, as passed in by the caller, when the sitter started.
    sitter_started_at: Option<i64>,
    /// Unix seconds. Always advanced by whole 1-minute steps only, so
    /// leftover seconds are never simulated.
    last_simulated: i64,
    training_points: u32,
    /// Expiry (Unix seconds) of an active call; `Some` iff a call is active.
    call_expires_at: Option<i64>,
    /// Next scheduled call attempt (Unix seconds), or `None`.
    next_call_at: Option<i64>,
    calls_started_today: u32,
    /// Local-day serial `calls_started_today` belongs to; `i64::MIN` = unset.
    call_day: i64,
    /// `local_day * 3 + third_index` of the most recent attempt; `-1` = none.
    last_attempt_third: i64,
    rng_state: u64,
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
    pub(crate) arrived_at: Option<i64>,
    pub(crate) rehomed_at: Option<i64>,
    pub(crate) sitter_started_at: Option<i64>,
    pub(crate) last_simulated: i64,
    pub(crate) training_points: u32,
    pub(crate) call_expires_at: Option<i64>,
    pub(crate) next_call_at: Option<i64>,
    pub(crate) calls_started_today: u32,
    pub(crate) call_day: i64,
    pub(crate) last_attempt_third: i64,
    pub(crate) rng_state: u64,
}

impl Pet {
    pub fn new(species: Species, now: i64) -> Self {
        let minute = now - now.rem_euclid(60);
        let mut seed = mix64(minute as u64 ^ 0x9E37_79B9_7F4A_7C15);
        for byte in species.id.bytes() {
            seed = mix64(seed ^ byte as u64);
        }
        Self::with_seed(species, now, seed)
    }

    fn with_seed(species: Species, now: i64, seed: u64) -> Self {
        // Floor to the whole minute: the first step starts here.
        let floored = now - now.rem_euclid(60);
        Self {
            species,
            fullness: MAX_STAT,
            happiness: MAX_STAT,
            cleanliness: MAX_STAT,
            health: MAX_STAT,
            arrived_at: Some(floored),
            rehomed_at: None,
            sitter_started_at: None,
            last_simulated: floored,
            training_points: 0,
            call_expires_at: None,
            next_call_at: None,
            calls_started_today: 0,
            call_day: i64::MIN,
            last_attempt_third: -1,
            rng_state: seed,
        }
    }

    /// Fixed-seed constructor for tests that pin exact call times.
    #[cfg(test)]
    pub(crate) fn new_with_seed(species: Species, now: i64, seed: u64) -> Self {
        Self::with_seed(species, now, seed)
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
            arrived_at: parts.arrived_at,
            rehomed_at: parts.rehomed_at,
            sitter_started_at: parts.sitter_started_at,
            last_simulated: parts.last_simulated,
            training_points: parts.training_points,
            call_expires_at: parts.call_expires_at,
            next_call_at: parts.next_call_at,
            calls_started_today: parts.calls_started_today,
            call_day: parts.call_day,
            last_attempt_third: parts.last_attempt_third,
            rng_state: parts.rng_state,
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
        self.rehomed_at.is_some()
    }

    pub fn arrived_at(&self) -> Option<i64> {
        self.arrived_at
    }

    pub fn rehomed_at(&self) -> Option<i64> {
        self.rehomed_at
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

    pub fn training_points(&self) -> u32 {
        self.training_points
    }

    pub fn call_expires_at(&self) -> Option<i64> {
        self.call_expires_at
    }

    pub fn next_call_at(&self) -> Option<i64> {
        self.next_call_at
    }

    pub fn calls_started_today(&self) -> u32 {
        self.calls_started_today
    }

    pub fn call_day(&self) -> i64 {
        self.call_day
    }

    pub fn last_attempt_third(&self) -> i64 {
        self.last_attempt_third
    }

    pub fn rng_state(&self) -> u64 {
        self.rng_state
    }

    pub fn is_call_active(&self) -> bool {
        self.call_expires_at.is_some()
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
                // Expiry has passed: draw the resume call now, using
                // `last_simulated` as the reference minute so this
                // matches the draw a resumed step would make.
                self.draw_on_resume(self.last_simulated, utc_offset_seconds);
            }
        }
    }

    fn step_minute(&mut self, step_start: i64, utc_offset_seconds: i32) {
        if self.is_rehomed() {
            return;
        }
        let mut resumed = false;
        if let Some(started) = self.sitter_started_at {
            if step_start < started.saturating_add(SITTER_DURATION_SECS) {
                // Frozen: the caller still advances `last_simulated`.
                return;
            }
            self.sitter_started_at = None;
            resumed = true;
        }

        let local_day = local_day_of(step_start, utc_offset_seconds);
        if self.call_day == i64::MIN {
            self.call_day = local_day;
        } else if local_day > self.call_day {
            // Forward into a new local day only; never on a backward change.
            self.call_day = local_day;
            self.calls_started_today = 0;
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
            // Set once, at the end of the minute step that dropped
            // health to 0; the early return above keeps later steps
            // from ever moving it.
            if self.rehomed_at.is_none() {
                self.rehomed_at = Some(step_start.saturating_add(60));
            }
            self.call_expires_at = None;
            self.next_call_at = None;
            return;
        }

        // A call already in progress ends on sleep, sickness or expiry.
        if let Some(expires) = self.call_expires_at {
            if !awake {
                self.call_expires_at = None;
                self.next_call_at = None;
                return;
            }
            if self.is_sick() {
                self.call_expires_at = None;
                self.draw_next_third(step_start, utc_offset_seconds);
                return;
            }
            if expires <= step_start + 60 {
                self.call_expires_at = None;
                self.draw_next_third(step_start, utc_offset_seconds);
                return;
            }
            return;
        }

        if let Some(scheduled) = self.next_call_at {
            if scheduled <= step_start {
                self.next_call_at = None;
                self.resolve_attempt(scheduled, step_start, utc_offset_seconds);
                return;
            }
        }

        if resumed {
            self.draw_on_resume(step_start, utc_offset_seconds);
        } else if awake {
            self.draw_lazy(step_start, utc_offset_seconds);
        }
    }

    /// Draw a call for the current third on the first awake step that
    /// needs one (no draw at load, midnight or in a special path).
    fn draw_lazy(&mut self, step_start: i64, utc_offset_seconds: i32) {
        if self.is_rehomed()
            || self.sitter_started_at.is_some()
            || self.call_expires_at.is_some()
            || self.next_call_at.is_some()
            || self.calls_started_today >= MAX_CALLS_PER_DAY
        {
            return;
        }
        let (day, idx) = third_of(step_start, utc_offset_seconds);
        if day * 3 + idx as i64 <= self.last_attempt_third {
            return;
        }
        self.next_call_at = self.draw_in_third(day, idx, step_start + 60, utc_offset_seconds);
    }

    /// After a missed attempt or a cancelled/expired call, draw the
    /// following third's attempt, if there is one.
    fn draw_next_third(&mut self, step_start: i64, utc_offset_seconds: i32) {
        if self.is_rehomed()
            || self.sitter_started_at.is_some()
            || self.call_expires_at.is_some()
            || self.calls_started_today >= MAX_CALLS_PER_DAY
        {
            self.next_call_at = None;
            return;
        }
        let (day, idx) = third_of(step_start, utc_offset_seconds);
        // If this third has not attempted yet (e.g. a call started in the
        // previous third expired just after the boundary), draw for it.
        if day * 3 + idx as i64 > self.last_attempt_third {
            if let Some(scheduled) =
                self.draw_in_third(day, idx, step_start + 60, utc_offset_seconds)
            {
                self.next_call_at = Some(scheduled);
                return;
            }
        }
        if idx >= 2 {
            self.next_call_at = None;
            return;
        }
        let next_start = local_to_unix(
            day,
            AWAKE_START_MINUTE + (idx as i64 + 1) * THIRD_MINUTES,
            utc_offset_seconds,
        );
        self.next_call_at = self.draw_in_third(day, idx + 1, next_start, utc_offset_seconds);
    }

    /// Draw on sitter resume: current third if it has not attempted yet,
    /// otherwise the next third (or none).
    fn draw_on_resume(&mut self, reference: i64, utc_offset_seconds: i32) {
        if self.is_rehomed()
            || self.sitter_started_at.is_some()
            || self.call_expires_at.is_some()
            || self.next_call_at.is_some()
            || self.calls_started_today >= MAX_CALLS_PER_DAY
            || !Self::is_awake_at(reference, utc_offset_seconds)
        {
            return;
        }
        let (day, idx) = third_of(reference, utc_offset_seconds);
        if day * 3 + idx as i64 > self.last_attempt_third {
            self.next_call_at = self.draw_in_third(day, idx, reference + 60, utc_offset_seconds);
            if self.next_call_at.is_some() {
                return;
            }
        }
        self.draw_next_third(reference, utc_offset_seconds);
    }

    fn resolve_attempt(&mut self, scheduled: i64, step_start: i64, utc_offset_seconds: i32) {
        let (day, idx) = third_of(scheduled, utc_offset_seconds);
        self.last_attempt_third = day * 3 + idx as i64;
        let eligible = Self::is_awake_at(step_start, utc_offset_seconds)
            && !self.is_sick()
            && !self.is_rehomed()
            && self.sitter_started_at.is_none()
            && self.calls_started_today < MAX_CALLS_PER_DAY
            && self.fullness > 50 * STAT_SCALE
            && self.happiness > 50 * STAT_SCALE
            && self.cleanliness > 50 * STAT_SCALE;
        if eligible {
            self.call_expires_at = Some(step_start.saturating_add(CALL_DURATION_SECS));
            self.calls_started_today += 1;
        } else {
            self.draw_next_third(step_start, utc_offset_seconds);
        }
    }

    /// Draw a random minute in third `idx` of local `day`, at or after
    /// `first_allowed` (minute-aligned Unix seconds). Returns `None` if
    /// no minute in the third remains.
    fn draw_in_third(
        &mut self,
        day: i64,
        idx: usize,
        first_allowed: i64,
        utc_offset_seconds: i32,
    ) -> Option<i64> {
        let start_minute = AWAKE_START_MINUTE + idx as i64 * THIRD_MINUTES;
        let first_minute = local_minute_of_day(first_allowed, utc_offset_seconds).max(start_minute);
        let count = (start_minute + THIRD_MINUTES) - first_minute;
        if count <= 0 {
            return None;
        }
        let picked = first_minute + (self.next_rng() % count as u64) as i64;
        Some(local_to_unix(day, picked, utc_offset_seconds))
    }

    fn next_rng(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.rng_state)
    }

    fn refuse_if_rehomed_or_sitter(&self) -> Result<(), Refusal> {
        if self.is_rehomed() {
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

    /// Catch up first, then refuse when asleep, rehomed or with the sitter.
    /// During a call, give a training point, end the call and draw the
    /// next third's attempt. Otherwise (including when sick but awake)
    /// happiness falls by 5, clamped at 0. Never touches health.
    pub fn train(&mut self, now: i64, utc_offset_seconds: i32) -> Result<TrainOutcome, Refusal> {
        self.advance_to(now, utc_offset_seconds);
        self.refuse_if_rehomed_or_sitter()?;
        if Self::is_asleep_at(now, utc_offset_seconds) {
            return Err(Refusal::Asleep);
        }
        if self.call_expires_at.is_some() {
            self.training_points += 1;
            self.call_expires_at = None;
            self.draw_next_third(self.last_simulated, utc_offset_seconds);
            return Ok(TrainOutcome::AnsweredCall);
        }
        self.happiness = clamp_stat(self.happiness - 5 * STAT_SCALE);
        Ok(TrainOutcome::NotCalling)
    }

    /// Catch up first, then refuse when rehomed, already active, or sick.
    pub fn start_sitter(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        self.advance_to(now, utc_offset_seconds);
        if self.is_rehomed() {
            return Err(Refusal::Rehomed);
        }
        if self.sitter_started_at.is_some() {
            return Err(Refusal::SitterAlreadyActive);
        }
        if self.is_sick() {
            return Err(Refusal::Sick);
        }
        self.sitter_started_at = Some(now);
        self.call_expires_at = None;
        self.next_call_at = None;
        Ok(())
    }

    /// Catch up first, then end sitter mode. Frozen time is never
    /// replayed: after this call, simulation resumes from `now` (or from
    /// the expiry moment, if the catch-up already passed it).
    pub fn end_sitter(&mut self, now: i64, utc_offset_seconds: i32) -> Result<(), Refusal> {
        let was_active = self.sitter_started_at.is_some();
        self.advance_to(now, utc_offset_seconds);
        if was_active {
            if self.sitter_started_at.is_some() {
                // Still active (expiry not reached): resume now and draw.
                self.sitter_started_at = None;
                self.draw_on_resume(self.last_simulated, utc_offset_seconds);
            }
            // Otherwise advance_to already ended it at expiry and drew.
            Ok(())
        } else {
            Err(Refusal::SitterNotActive)
        }
    }
}

fn local_day_of(now: i64, utc_offset_seconds: i32) -> i64 {
    now.saturating_add(utc_offset_seconds as i64)
        .div_euclid(86_400)
}

fn local_minute_of_day(now: i64, utc_offset_seconds: i32) -> i64 {
    now.saturating_add(utc_offset_seconds as i64)
        .rem_euclid(86_400)
        / 60
}

/// (Local day, third index) of a minute in the awake window; panics
/// only if called for a non-awake minute, which callers guard against
/// by checking awake first. Thirds are clamped so a 22:00 reference
/// (handled by callers) never reaches here.
fn third_of(now: i64, utc_offset_seconds: i32) -> (i64, usize) {
    let minute = local_minute_of_day(now, utc_offset_seconds);
    let idx = ((minute - AWAKE_START_MINUTE) / THIRD_MINUTES).clamp(0, 2) as usize;
    (local_day_of(now, utc_offset_seconds), idx)
}

fn local_to_unix(day: i64, minute_of_day: i64, utc_offset_seconds: i32) -> i64 {
    day * 86_400 + minute_of_day * 60 - utc_offset_seconds as i64
}

/// splitmix64 finaliser: a deterministic 64-bit mix.
pub(crate) fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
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
    fn new_pet_has_arrived_at_floored_and_no_rehomed_at() {
        let pet = Pet::new(DOG, T_08 + 30);
        assert_eq!(pet.arrived_at(), Some(T_08));
        assert_eq!(pet.rehomed_at(), None);
        assert!(!pet.is_rehomed());

        // A seeded test pet is welcomed the same way.
        let pet = seeded(42);
        assert_eq!(pet.arrived_at(), Some(T_08));
        assert_eq!(pet.rehomed_at(), None);
    }

    #[test]
    fn rehomed_at_is_set_once_at_the_health_zero_step_and_frozen() {
        let mut pet = dog();
        pet.fullness = MIN_STAT;
        pet.cleanliness = MIN_STAT;
        pet.health = 2;
        assert_eq!(pet.rehomed_at(), None);
        pet.advance_to(T_08 + 60, 0);
        assert_eq!(pet.health(), MIN_STAT);
        assert!(pet.is_rehomed());
        // `step_start + 60` of the step that dropped health to 0.
        assert_eq!(pet.rehomed_at(), Some(T_08 + 60));
        assert_eq!(pet.arrived_at(), Some(T_08));

        // Further simulation moves `last_simulated` but never the
        // timestamp, and never simulates a rehomed pet.
        pet.advance_to(T_08 + 2 * HOUR, 0);
        assert_eq!(pet.rehomed_at(), Some(T_08 + 60));
        assert_eq!(pet.last_simulated(), T_08 + 2 * HOUR);
        assert_eq!(pet.health(), MIN_STAT);
    }

    #[test]
    fn natural_rehoming_sets_rehomed_at_after_arrival_and_keeps_it() {
        let mut pet = dog();
        pet.advance_to(T_08 + 65 * HOUR, 0);
        assert!(!pet.is_rehomed());
        assert_eq!(pet.rehomed_at(), None);
        pet.advance_to(T_08 + 72 * HOUR, 0);
        assert!(pet.is_rehomed());
        let rehomed_at = pet.rehomed_at().expect("rehomed_at set");
        assert!(rehomed_at > pet.arrived_at().unwrap());
        assert!(rehomed_at <= pet.last_simulated());
        pet.advance_to(T_08 + 72 * HOUR + DAY, 0);
        assert_eq!(pet.rehomed_at(), Some(rehomed_at));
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
        pet.rehomed_at = Some(T_08);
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
        pet.rehomed_at = Some(T_08);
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

    // --- Call scheduling (M5 step 1) ---

    fn seeded(seed: u64) -> Pet {
        Pet::new_with_seed(DOG, T_08, seed)
    }

    fn care(pet: &mut Pet, now: i64) {
        let _ = pet.clean(now, 0);
        let _ = pet.feed(now, 0);
        let _ = pet.play(now, 0);
    }

    fn advance_until_next_call(pet: &mut Pet) -> i64 {
        for _ in 0..400 {
            pet.advance_to(pet.last_simulated() + 60, 0);
            if pet.next_call_at().is_some() {
                return pet.next_call_at().unwrap();
            }
        }
        panic!("no call scheduled");
    }

    fn advance_until_call(pet: &mut Pet) {
        for _ in 0..400 {
            pet.advance_to(pet.last_simulated() + 60, 0);
            if pet.is_call_active() {
                return;
            }
        }
        panic!("no call started");
    }

    #[test]
    fn fixed_seed_draws_the_same_call_in_the_first_third() {
        let mut a = seeded(42);
        let mut b = seeded(42);
        a.advance_to(T_08 + 60, 0);
        b.advance_to(T_08 + 60, 0);
        assert_eq!(a.next_call_at(), b.next_call_at());
        let scheduled = a.next_call_at().unwrap();
        assert!(scheduled > T_08 && scheduled <= T_08 + 4 * HOUR + 40 * 60);
        assert_eq!(a.last_attempt_third(), -1);
    }

    #[test]
    fn eligible_pet_gets_a_call_that_expires_after_15_minutes() {
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        let expires = pet.call_expires_at().unwrap();
        assert_eq!(expires, pet.last_simulated() + 840); // last step already advanced 60 past the start
        assert_eq!(pet.calls_started_today(), 1);
        pet.advance_to(expires - 1, 0);
        assert!(pet.is_call_active());
        pet.advance_to(expires, 0);
        assert!(!pet.is_call_active());
        assert_eq!(pet.calls_started_today(), 1);
        assert!(pet.next_call_at().is_some());
    }

    #[test]
    fn ineligible_attempt_is_missed_once_with_no_second_try_that_third() {
        let mut pet = seeded(7);
        let scheduled = advance_until_next_call(&mut pet);
        let first_third_start = T_08;
        assert!(scheduled > first_third_start && scheduled <= first_third_start + 280 * 60);
        pet.fullness = pts(50); // not strictly above 50
        pet.advance_to(scheduled + 60, 0);
        assert!(!pet.is_call_active());
        assert_eq!(pet.calls_started_today(), 0);
        let next = pet.next_call_at().expect("next third drawn");
        assert!(next >= first_third_start + 280 * 60, "next third only");
    }

    #[test]
    fn sick_pet_misses_the_attempt() {
        let mut pet = seeded(7);
        let scheduled = advance_until_next_call(&mut pet);
        pet.advance_to(scheduled, 0);
        pet.health = pts(49);
        pet.advance_to(scheduled + 60, 0);
        assert!(!pet.is_call_active());
        assert_eq!(pet.calls_started_today(), 0);
    }

    #[test]
    fn sitter_clears_the_schedule_and_draws_again_on_resume() {
        let mut pet = seeded(7);
        let scheduled = advance_until_next_call(&mut pet);
        assert_eq!(pet.start_sitter(pet.last_simulated(), 0), Ok(()));
        assert_eq!(pet.next_call_at(), None);
        assert!(!pet.is_call_active());
        let end = pet.last_simulated() + 30 * 60;
        assert_eq!(pet.end_sitter(end, 0), Ok(()));
        let redrawn = pet.next_call_at().expect("drawn on resume");
        assert!(redrawn > end && redrawn <= T_08 + 280 * 60, "same third");
        assert_eq!(pet.calls_started_today(), 0);
        let _ = scheduled;
    }

    #[test]
    fn resume_after_an_attempt_in_this_third_draws_the_next_third() {
        let mut pet = seeded(7);
        advance_until_next_call(&mut pet);
        let now = pet.last_simulated();
        // Pretend this third already had its attempt.
        pet.last_attempt_third = local_day_of(now, 0) * 3;
        assert_eq!(pet.start_sitter(now, 0), Ok(()));
        assert_eq!(pet.end_sitter(now + 600, 0), Ok(()));
        let next = pet.next_call_at().expect("next third drawn");
        assert!(next >= T_08 + 280 * 60);
    }

    #[test]
    fn sitter_start_cancels_an_active_call() {
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        assert_eq!(pet.start_sitter(pet.last_simulated(), 0), Ok(()));
        assert!(!pet.is_call_active());
        assert_eq!(pet.next_call_at(), None);
    }

    #[test]
    fn active_call_ends_on_sleep_sickness_and_rehoming_but_not_a_low_stat() {
        // Sleep: pin the call past 22:00.
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        pet.call_expires_at = Some(T_08 + 14 * HOUR + HOUR);
        pet.advance_to(T_08 + 14 * HOUR + 60, 0);
        assert!(!pet.is_call_active());
        assert_eq!(pet.next_call_at(), None);

        // Sickness after decay.
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        pet.health = pts(49);
        pet.advance_to(pet.last_simulated() + 60, 0);
        assert!(!pet.is_call_active());
        assert!(pet.next_call_at().is_some());

        // Rehoming after decay.
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        pet.fullness = MIN_STAT;
        pet.cleanliness = MIN_STAT;
        pet.health = 2;
        pet.advance_to(pet.last_simulated() + 60, 0);
        assert!(pet.is_rehomed());
        assert!(!pet.is_call_active());
        assert_eq!(pet.next_call_at(), None);

        // A stat merely at 50 does not cancel.
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        pet.call_expires_at = Some(pet.last_simulated() + 900);
        pet.fullness = pts(50);
        pet.advance_to(pet.last_simulated() + 60, 0);
        assert!(pet.is_call_active());
    }

    #[test]
    fn three_calls_per_day_is_the_daily_limit() {
        let mut pet = seeded(7);
        let mut seen = std::collections::BTreeSet::new();
        let mut max_seen = 0;
        for minute in 1..=3 * 24 * 60 {
            let now = T_08 + minute * 60;
            pet.advance_to(now, 0);
            if minute % 60 == 0 {
                care(&mut pet, now);
            }
            if pet.last_attempt_third() != -1 {
                seen.insert(pet.last_attempt_third());
            }
            max_seen = max_seen.max(pet.calls_started_today());
            assert!(pet.calls_started_today() <= 3);
        }
        assert_eq!(seen.len(), 9);
        assert_eq!(max_seen, 3);
    }

    #[test]
    fn offset_changes_never_allow_a_fourth_call() {
        let mut pet = seeded(7);
        pet.advance_to(T_08 + 60, 0);
        pet.calls_started_today = 3;
        pet.call_day = local_day_of(T_08, 0);
        pet.next_call_at = None;
        for offset in [3600, -3600, 7200, 0] {
            pet.advance_to(pet.last_simulated() + 60, offset);
            assert_eq!(pet.calls_started_today(), 3);
            assert_eq!(pet.next_call_at(), None);
            assert!(!pet.is_call_active());
        }
    }

    #[test]
    fn call_scheduling_matches_second_by_second_and_one_big_advance() {
        let end = T_08 + 2 * DAY;
        let mut stepwise = seeded(99);
        for now in (T_08 + 1)..=end {
            stepwise.advance_to(now, 0);
        }
        let mut big = seeded(99);
        big.advance_to(end, 0);
        assert_eq!(stepwise, big);
    }

    // --- Pet::train (M5 step 3) ---

    #[test]
    fn train_during_a_call_gives_a_point_ends_the_call_and_draws_the_next_third() {
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        assert_eq!(pet.calls_started_today(), 1);
        // Health is untouched even when sick at the moment of answering:
        // the call was already active, and Train never changes health.
        pet.health = pts(49);
        let now = pet.last_simulated();

        assert_eq!(pet.train(now, 0), Ok(TrainOutcome::AnsweredCall));
        assert_eq!(pet.training_points(), 1);
        assert!(!pet.is_call_active());
        assert_eq!(pet.health(), pts(49));
        assert!(!pet.is_rehomed());
        // The call already counted as started; answering draws only the
        // next third, never a second attempt in this one.
        assert_eq!(pet.calls_started_today(), 1);
        let next = pet.next_call_at().expect("next third drawn");
        assert!(next > now);
        assert!(next >= T_08 + 280 * 60, "next third only");
    }

    #[test]
    fn train_without_a_call_costs_happiness_and_draws_nothing() {
        let mut pet = dog();
        pet.happiness = pts(50);
        pet.health = pts(70);
        assert_eq!(pet.train(T_08, 0), Ok(TrainOutcome::NotCalling));
        assert_eq!(pet.happiness(), pts(45));
        assert_eq!(pet.health(), pts(70));
        assert_eq!(pet.training_points(), 0);
        assert!(!pet.is_call_active());
        assert_eq!(pet.next_call_at(), None);
    }

    #[test]
    fn train_catches_up_first() {
        let mut pet = dog();
        // One hour of decay (happiness -5) before the -5 for not calling.
        assert_eq!(pet.train(T_08 + HOUR, 0), Ok(TrainOutcome::NotCalling));
        assert_eq!(pet.happiness(), pts(90));
        assert_eq!(pet.last_simulated(), T_08 + HOUR);
    }

    #[test]
    fn train_after_a_call_expires_is_not_calling() {
        let mut pet = seeded(7);
        advance_until_call(&mut pet);
        let expires = pet.call_expires_at().unwrap();
        pet.advance_to(expires, 0);
        assert!(!pet.is_call_active());
        let happiness = pet.happiness();
        assert_eq!(pet.train(expires, 0), Ok(TrainOutcome::NotCalling));
        assert_eq!(pet.happiness(), happiness - 5 * STAT_SCALE);
        assert_eq!(pet.training_points(), 0);
    }

    #[test]
    fn train_is_refused_asleep_rehomed_or_with_the_sitter() {
        let mut pet = Pet::new(DOG, T_08 + 14 * HOUR); // 22:00
        assert_eq!(pet.train(T_08 + 14 * HOUR, 0), Err(Refusal::Asleep));
        assert_eq!(pet.happiness(), MAX_STAT);
        assert_eq!(pet.training_points(), 0);

        let mut pet = dog();
        pet.rehomed_at = Some(T_08);
        assert_eq!(pet.train(T_08, 0), Err(Refusal::Rehomed));
        assert_eq!(pet.training_points(), 0);

        let mut pet = dog();
        assert_eq!(pet.start_sitter(T_08, 0), Ok(()));
        assert_eq!(pet.train(T_08 + HOUR, 0), Err(Refusal::SitterActive));
        assert_eq!(pet.happiness(), MAX_STAT);
        assert_eq!(pet.training_points(), 0);
    }

    #[test]
    fn train_sick_but_awake_is_not_calling_not_refused() {
        let mut pet = dog();
        pet.health = pts(49);
        pet.happiness = pts(50);
        assert_eq!(pet.train(T_08, 0), Ok(TrainOutcome::NotCalling));
        assert_eq!(pet.happiness(), pts(45));
        assert_eq!(pet.health(), pts(49));
        assert!(!pet.is_rehomed());
        assert_eq!(pet.training_points(), 0);
    }

    #[test]
    fn train_not_calling_clamps_happiness_at_zero_from_below_five() {
        let mut pet = dog();
        pet.happiness = pts(4); // below the -5, so the clamp binds
        pet.health = pts(70);
        assert_eq!(pet.train(T_08, 0), Ok(TrainOutcome::NotCalling));
        assert_eq!(pet.happiness(), MIN_STAT);
        assert_eq!(pet.health(), pts(70));
    }
}
