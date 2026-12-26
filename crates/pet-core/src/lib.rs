//! Pure pet state and rules. No graphics, and never reads the system
//! clock: callers pass in `now` (Unix seconds) and the UTC offset.

pub mod pet;
pub mod save;
pub mod species;

pub use pet::{
    Pet, Refusal, TrainOutcome, CALL_DURATION_SECS, MAX_CALLS_PER_DAY, SITTER_DURATION_SECS,
};
pub use save::{deserialize_pet, serialize_pet, SaveError, SAVE_VERSION};
pub use species::{Species, DOG, MAX_STAT, MIN_STAT, STAT_SCALE};
