//! Pure pet state and rules. No graphics, and never reads the system
//! clock: callers pass in `now` (Unix seconds) and the UTC offset.

pub mod pet;
pub mod species;

pub use pet::{Pet, Refusal, SITTER_DURATION_SECS};
pub use species::{Species, DOG, MAX_STAT, MIN_STAT, STAT_SCALE};
