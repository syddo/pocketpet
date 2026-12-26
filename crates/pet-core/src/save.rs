//! Save format: JSON, version 1. Pure serialisation only — no file I/O
//! and no clock. `pet-app` owns the file, the temp-file rename and the
//! clock; this module only turns a [`Pet`] into JSON and back, rejecting
//! anything corrupt or out of range instead of silently repairing it.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::pet::{Pet, SavedPet};
use crate::species::{Species, MAX_STAT, MIN_STAT};

/// The only save version this build can read or write.
pub const SAVE_VERSION: u32 = 1;

/// Why a save could not be read. Kept distinct from I/O errors, which
/// belong to `pet-app`: a `SaveError` means the bytes were read but are
/// not a valid version-1 save.
#[derive(Debug)]
pub enum SaveError {
    /// Well-formed JSON, but `version` is not [`SAVE_VERSION`].
    UnknownVersion(u32),
    /// Not parseable JSON, or fields missing / of the wrong type.
    Json(serde_json::Error),
    /// Parseable, but a value is out of range or inconsistent.
    Invalid(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::UnknownVersion(version) => {
                write!(f, "unknown save version {version}")
            }
            SaveError::Json(err) => write!(f, "invalid save JSON: {err}"),
            SaveError::Invalid(reason) => write!(f, "invalid save: {reason}"),
        }
    }
}

impl std::error::Error for SaveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SaveError::Json(err) => Some(err),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveData {
    version: u32,
    species: Species,
    fullness: i32,
    happiness: i32,
    cleanliness: i32,
    health: i32,
    rehomed: bool,
    sitter_started_at: Option<i64>,
    last_simulated: i64,
    training_points: u32,
    call_expires_at: Option<i64>,
    next_call_at: Option<i64>,
    calls_started_today: u32,
    call_day: i64,
    last_attempt_third: i64,
    rng_state: u64,
}

fn check_stat(name: &str, value: i32) -> Result<(), SaveError> {
    if !(MIN_STAT..=MAX_STAT).contains(&value) {
        return Err(SaveError::Invalid(format!(
            "{name} {value} is outside {MIN_STAT}..={MAX_STAT}"
        )));
    }
    Ok(())
}

/// Serialise `pet` as pretty-printed JSON with `version: 1`.
pub fn serialize_pet(pet: &Pet) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&SaveData {
        version: SAVE_VERSION,
        species: pet.species(),
        fullness: pet.fullness(),
        happiness: pet.happiness(),
        cleanliness: pet.cleanliness(),
        health: pet.health(),
        rehomed: pet.is_rehomed(),
        sitter_started_at: pet.sitter_started_at(),
        last_simulated: pet.last_simulated(),
        training_points: pet.training_points(),
        call_expires_at: pet.call_expires_at(),
        next_call_at: pet.next_call_at(),
        calls_started_today: pet.calls_started_today(),
        call_day: pet.call_day(),
        last_attempt_third: pet.last_attempt_third(),
        rng_state: pet.rng_state(),
    })
}

/// Parse a save back into a [`Pet`]. Rejects unknown versions, unknown
/// species, out-of-range stats and inconsistent states (health 0 without
/// `rehomed`, or a rehomed pet still with a sitter, etc.). A
/// `sitter_started_at` ahead of `last_simulated` is *not* rejected: a
/// backwards clock legitimately rewinds `last_simulated` below it.
pub fn deserialize_pet(json: &str) -> Result<Pet, SaveError> {
    let data: SaveData = serde_json::from_str(json).map_err(SaveError::Json)?;
    if data.version != SAVE_VERSION {
        return Err(SaveError::UnknownVersion(data.version));
    }
    check_stat("fullness", data.fullness)?;
    check_stat("happiness", data.happiness)?;
    check_stat("cleanliness", data.cleanliness)?;
    check_stat("health", data.health)?;
    if (data.health == MIN_STAT) != data.rehomed {
        return Err(SaveError::Invalid(
            "health is 0 exactly when the pet is rehomed".to_owned(),
        ));
    }
    if data.rehomed && data.sitter_started_at.is_some() {
        return Err(SaveError::Invalid(
            "a rehomed pet cannot have an active sitter".to_owned(),
        ));
    }
    Ok(Pet::from_saved(SavedPet {
        species: data.species,
        fullness: data.fullness,
        happiness: data.happiness,
        cleanliness: data.cleanliness,
        health: data.health,
        rehomed: data.rehomed,
        sitter_started_at: data.sitter_started_at,
        last_simulated: data.last_simulated,
        training_points: data.training_points,
        call_expires_at: data.call_expires_at,
        next_call_at: data.next_call_at,
        calls_started_today: data.calls_started_today,
        call_day: data.call_day,
        last_attempt_third: data.last_attempt_third,
        rng_state: data.rng_state,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::DOG;

    const T_08: i64 = 1_767_254_400;
    const HOUR: i64 = 3600;
    const DAY: i64 = 86_400;

    fn round_trip(pet: &Pet) -> Pet {
        deserialize_pet(&serialize_pet(pet).unwrap()).unwrap()
    }

    #[test]
    fn round_trip_preserves_everything() {
        let mut pet = Pet::new(DOG, T_08 + 30);
        pet.advance_to(T_08 + 5 * HOUR + 42, 0);
        assert_eq!(pet.last_simulated(), T_08 + 5 * HOUR);
        let restored = round_trip(&pet);
        assert_eq!(restored, pet);
        // The JSON carries version 1 and the species by id only.
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"version\": 1"));
        assert!(json.contains("\"species\": \"dog\""));
    }

    #[test]
    fn round_trip_preserves_sitter_and_rehomed() {
        let mut pet = Pet::new(DOG, T_08);
        assert_eq!(pet.start_sitter(T_08 + HOUR + 30, 0), Ok(()));
        pet.advance_to(T_08 + 2 * DAY, 0);
        assert_eq!(round_trip(&pet), pet);

        let mut pet = Pet::new(DOG, T_08);
        pet.advance_to(T_08 + 72 * HOUR, 0);
        assert!(pet.is_rehomed());
        assert_eq!(round_trip(&pet), pet);
    }

    #[test]
    fn loaded_pet_advanced_to_t_matches_minute_by_minute() {
        let mut original = Pet::new(DOG, T_08);
        original.advance_to(T_08 + 3 * HOUR, 0);
        let mut loaded = round_trip(&original);
        let mut stepwise = Pet::new(DOG, T_08);
        stepwise.advance_to(T_08 + 3 * HOUR, 0);

        let end = T_08 + 40 * HOUR + 17;
        for now in (T_08 + 3 * HOUR + 1)..=end {
            stepwise.advance_to(now, 0);
        }
        loaded.advance_to(end, 0);
        assert_eq!(loaded, stepwise);
    }

    #[test]
    fn loaded_pet_matches_across_sitter_expiry() {
        let mut original = Pet::new(DOG, T_08);
        assert_eq!(original.start_sitter(T_08, 0), Ok(()));
        let mut loaded = round_trip(&original);
        let end = T_08 + 14 * DAY + 5 * HOUR;
        loaded.advance_to(end, 0);

        let mut stepwise = Pet::new(DOG, T_08);
        assert_eq!(stepwise.start_sitter(T_08, 0), Ok(()));
        for now in (T_08 + 1)..=end {
            stepwise.advance_to(now, 0);
        }
        assert_eq!(loaded, stepwise);
        assert!(!loaded.is_sitter_active());
    }

    #[test]
    fn backwards_clock_on_load_rewinds_without_simulating() {
        let mut pet = Pet::new(DOG, T_08);
        pet.advance_to(T_08 + 10 * HOUR, 0);
        let mut loaded = round_trip(&pet);
        loaded.advance_to(T_08 + 2 * HOUR, 0);
        assert_eq!(loaded.last_simulated(), T_08 + 2 * HOUR);
        assert_eq!(loaded.fullness(), pet.fullness());
        // A later advance replays from the rewound pointer, decaying
        // once more from the already-decayed stats (SPEC §4).
        loaded.advance_to(T_08 + 2 * HOUR + 60, 0);
        assert_eq!(loaded.fullness(), pet.fullness() - 16);
    }

    fn valid_json() -> serde_json::Value {
        serde_json::from_str(&serialize_pet(&Pet::new(DOG, T_08)).unwrap()).unwrap()
    }

    #[test]
    fn unknown_version_is_rejected() {
        let mut value = valid_json();
        value["version"] = serde_json::json!(2);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::UnknownVersion(2))
        ));
        value["version"] = serde_json::json!(0);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::UnknownVersion(0))
        ));
    }

    #[test]
    fn active_call_with_zero_calls_started_today_round_trips() {
        // A forward offset jump can reset the count mid-call; that state
        // is legitimate and must save and load.
        let mut value = valid_json();
        value["last_simulated"] = serde_json::json!(T_08);
        value["call_expires_at"] = serde_json::json!(T_08 + 900);
        value["next_call_at"] = serde_json::Value::Null;
        value["calls_started_today"] = serde_json::json!(0);
        value["last_attempt_third"] = serde_json::json!(0);
        let pet = deserialize_pet(&value.to_string()).unwrap();
        assert!(pet.is_call_active());
        assert_eq!(pet.calls_started_today(), 0);
        assert_eq!(round_trip(&pet), pet);
    }

    #[test]
    fn corrupt_json_and_unknown_species_are_rejected() {
        assert!(matches!(
            deserialize_pet("{not json"),
            Err(SaveError::Json(_))
        ));
        let mut value = valid_json();
        value["species"] = serde_json::json!("cat");
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Json(_))
        ));
        value = valid_json();
        value.as_object_mut().unwrap().remove("happiness");
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Json(_))
        ));
    }

    #[test]
    fn out_of_range_and_inconsistent_stats_are_rejected() {
        for (field, bad) in [
            ("fullness", -1),
            ("happiness", MAX_STAT + 1),
            ("cleanliness", -120),
            ("health", MAX_STAT + 60),
        ] {
            let mut value = valid_json();
            value[field] = serde_json::json!(bad);
            assert!(
                matches!(
                    deserialize_pet(&value.to_string()),
                    Err(SaveError::Invalid(_))
                ),
                "{field} = {bad}"
            );
        }
        // Health 0 without rehomed, and rehomed with health above 0.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        let mut value = valid_json();
        value["rehomed"] = serde_json::json!(true);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }
}
