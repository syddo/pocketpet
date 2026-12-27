//! Save format: JSON, version 3 (versions 1 and 2 still load). Pure
//! serialisation only — no file I/O and no clock. `pet-app` owns the
//! file, the temp-file rename and the clock; this module only turns a
//! [`Pet`] into JSON and back, rejecting anything corrupt or out of
//! range instead of silently repairing it.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::pet::{mix64, Pet, SavedPet};
use crate::species::{Species, MAX_STAT, MIN_STAT};

/// The save version this build writes. Versions 1 and 2 saves still load.
pub const SAVE_VERSION: u32 = 3;

/// Why a save could not be read. Kept distinct from I/O errors, which
/// belong to `pet-app`: a `SaveError` means the bytes were read but are
/// not a valid version 1, version 2 or version 3 save.
#[derive(Debug)]
pub enum SaveError {
    /// Well-formed JSON, but `version` is none of 1, 2 or 3.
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

/// Just the `version` field, read first to choose the format struct.
#[derive(Debug, Deserialize)]
struct VersionProbe {
    version: u32,
}

/// The version 2 save format: the M4 fields plus the training state.
/// Preserved exactly as version 2 wrote it, including the redundant
/// `rehomed` bool; it is migrated to version 3 on load.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveDataV2 {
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

/// The version 3 save format: the version 2 fields, but the stay
/// timestamps replace the redundant `rehomed` bool — rehoming is
/// derived from `rehomed_at.is_some()`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveData {
    version: u32,
    species: Species,
    fullness: i32,
    happiness: i32,
    cleanliness: i32,
    health: i32,
    arrived_at: Option<i64>,
    rehomed_at: Option<i64>,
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

/// The version 1 (M4) save format: exactly the M4 fields, no training
/// fields. `deny_unknown_fields` rejects a version 1 file that carries
/// any training field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveDataV1 {
    version: u32,
    species: Species,
    fullness: i32,
    happiness: i32,
    cleanliness: i32,
    health: i32,
    rehomed: bool,
    sitter_started_at: Option<i64>,
    last_simulated: i64,
}

fn check_stat(name: &str, value: i32) -> Result<(), SaveError> {
    if !(MIN_STAT..=MAX_STAT).contains(&value) {
        return Err(SaveError::Invalid(format!(
            "{name} {value} is outside {MIN_STAT}..={MAX_STAT}"
        )));
    }
    Ok(())
}

/// Serialise `pet` as pretty-printed JSON with `version: 3`.
pub fn serialize_pet(pet: &Pet) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&SaveData {
        version: SAVE_VERSION,
        species: pet.species(),
        fullness: pet.fullness(),
        happiness: pet.happiness(),
        cleanliness: pet.cleanliness(),
        health: pet.health(),
        arrived_at: pet.arrived_at(),
        rehomed_at: pet.rehomed_at(),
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

/// `is_rehomed` is the stored `rehomed` bool for versions 1 and 2,
/// and `rehomed_at.is_some()` for version 3.
fn validate_old_fields(
    fullness: i32,
    happiness: i32,
    cleanliness: i32,
    health: i32,
    is_rehomed: bool,
    sitter_started_at: Option<i64>,
) -> Result<(), SaveError> {
    check_stat("fullness", fullness)?;
    check_stat("happiness", happiness)?;
    check_stat("cleanliness", cleanliness)?;
    check_stat("health", health)?;
    if (health == MIN_STAT) != is_rehomed {
        return Err(SaveError::Invalid(
            "health is 0 exactly when the pet is rehomed".to_owned(),
        ));
    }
    if is_rehomed && sitter_started_at.is_some() {
        return Err(SaveError::Invalid(
            "a rehomed pet cannot have an active sitter".to_owned(),
        ));
    }
    Ok(())
}

/// Training-state validation shared by versions 2 and 3; `is_rehomed`
/// is the stored bool for version 2 and `rehomed_at.is_some()` for
/// version 3.
fn validate_training(
    is_rehomed: bool,
    sitter_started_at: Option<i64>,
    call_expires_at: Option<i64>,
    next_call_at: Option<i64>,
    calls_started_today: u32,
    last_attempt_third: i64,
    last_simulated: i64,
) -> Result<(), SaveError> {
    if call_expires_at.is_some() && next_call_at.is_some() {
        return Err(SaveError::Invalid(
            "a pet cannot have both an active and a scheduled call".to_owned(),
        ));
    }
    if (call_expires_at.is_some() || next_call_at.is_some())
        && (is_rehomed || sitter_started_at.is_some())
    {
        return Err(SaveError::Invalid(
            "a call cannot be active or scheduled while rehomed or with the sitter".to_owned(),
        ));
    }
    if calls_started_today > 3 {
        return Err(SaveError::Invalid(format!(
            "calls_started_today {calls_started_today} is outside 0..=3"
        )));
    }
    if next_call_at.is_some() && calls_started_today == 3 {
        return Err(SaveError::Invalid(
            "a scheduled call with calls_started_today == 3".to_owned(),
        ));
    }
    if last_attempt_third < -1 {
        return Err(SaveError::Invalid(format!(
            "last_attempt_third {last_attempt_third} is below -1"
        )));
    }
    if last_attempt_third >= 0 {
        // Must be `day * 3 + index` with index in 0..=2.
        let index = last_attempt_third.rem_euclid(3);
        if !(0..=2).contains(&index) {
            return Err(SaveError::Invalid(format!(
                "last_attempt_third {last_attempt_third} is not day * 3 + index with index in 0..=2"
            )));
        }
    }
    if let Some(expires) = call_expires_at {
        if expires % 60 != 0 || !(last_simulated < expires && expires <= last_simulated + 900) {
            return Err(SaveError::Invalid(
                "call_expires_at must be minute-aligned and within 15 minutes after last_simulated"
                    .to_owned(),
            ));
        }
    }
    if let Some(next) = next_call_at {
        if next % 60 != 0 || next < last_simulated {
            return Err(SaveError::Invalid(
                "next_call_at must be minute-aligned and not before last_simulated".to_owned(),
            ));
        }
    }
    Ok(())
}

/// Version 3 stay timestamps: a pet cannot be rehomed before it
/// arrived. The health 0 ⇔ `rehomed_at.is_some()` check lives in
/// `validate_old_fields`. No ordering against `last_simulated` is
/// required: a backwards clock legitimately rewinds it below either
/// timestamp, as it can below `sitter_started_at`.
fn validate_stay_timestamps(
    arrived_at: Option<i64>,
    rehomed_at: Option<i64>,
) -> Result<(), SaveError> {
    if let (Some(arrived), Some(rehomed)) = (arrived_at, rehomed_at) {
        if rehomed < arrived {
            return Err(SaveError::Invalid(
                "rehomed_at is before arrived_at".to_owned(),
            ));
        }
    }
    Ok(())
}

/// Migrate a version 1 or 2 `rehomed` bool to `rehomed_at`. A
/// migrated already-rehomed pet gets `Some(last_simulated)` as a
/// **stand-in, not the actual rehoming time**: the old formats stored
/// no rehoming time, so only the invariant health 0 ⇔
/// `rehomed_at.is_some()` can be kept, and such a pet shows the
/// farewell card without a stay duration (`arrived_at` is `None`).
fn migrated_rehomed_at(rehomed: bool, last_simulated: i64) -> Option<i64> {
    if rehomed {
        Some(last_simulated)
    } else {
        None
    }
}

/// Deterministic migration seed for a version 1 save: a splitmix64-style
/// mix of the saved data only — species id, `last_simulated`, the four
/// stats, `rehomed` and `sitter_started_at`. No clock, no app input.
fn migration_rng_state(data: &SaveDataV1) -> u64 {
    let mut seed = mix64(data.last_simulated as u64 ^ 0x9E37_79B9_7F4A_7C15);
    for byte in data.species.id.bytes() {
        seed = mix64(seed ^ byte as u64);
    }
    for stat in [data.fullness, data.happiness, data.cleanliness, data.health] {
        seed = mix64(seed ^ stat as i64 as u64);
    }
    seed = mix64(seed ^ data.rehomed as u64);
    seed = mix64(
        seed ^ match data.sitter_started_at {
            Some(started) => 1 | ((started as u64) << 1),
            None => 0,
        },
    );
    seed
}

/// Parse a save back into a [`Pet`]. Rejects unknown versions, unknown
/// species, out-of-range stats and inconsistent states (health 0 without
/// a `rehomed_at`, or a rehomed pet still with a sitter, etc.). A
/// `sitter_started_at` ahead of `last_simulated` is *not* rejected: a
/// backwards clock legitimately rewinds `last_simulated` below it.
/// Version 1 saves load as the same pet with training state defaulted.
/// Versions 1 and 2 load as the same pet, with `arrived_at = None` and
/// a rehomed pet's `rehomed_at` set to the `last_simulated` stand-in
/// (see `migrated_rehomed_at`); the next save writes version 3.
pub fn deserialize_pet(json: &str) -> Result<Pet, SaveError> {
    let probe: VersionProbe = serde_json::from_str(json).map_err(SaveError::Json)?;
    match probe.version {
        1 => {
            let data: SaveDataV1 = serde_json::from_str(json).map_err(SaveError::Json)?;
            if data.version != 1 {
                return Err(SaveError::UnknownVersion(data.version));
            }
            validate_old_fields(
                data.fullness,
                data.happiness,
                data.cleanliness,
                data.health,
                data.rehomed,
                data.sitter_started_at,
            )?;
            Ok(Pet::from_saved(SavedPet {
                species: data.species,
                fullness: data.fullness,
                happiness: data.happiness,
                cleanliness: data.cleanliness,
                health: data.health,
                arrived_at: None,
                rehomed_at: migrated_rehomed_at(data.rehomed, data.last_simulated),
                sitter_started_at: data.sitter_started_at,
                last_simulated: data.last_simulated,
                training_points: 0,
                call_expires_at: None,
                next_call_at: None,
                calls_started_today: 0,
                call_day: i64::MIN,
                last_attempt_third: -1,
                rng_state: migration_rng_state(&data),
            }))
        }
        2 => {
            let data: SaveDataV2 = serde_json::from_str(json).map_err(SaveError::Json)?;
            if data.version != 2 {
                return Err(SaveError::UnknownVersion(data.version));
            }
            validate_old_fields(
                data.fullness,
                data.happiness,
                data.cleanliness,
                data.health,
                data.rehomed,
                data.sitter_started_at,
            )?;
            validate_training(
                data.rehomed,
                data.sitter_started_at,
                data.call_expires_at,
                data.next_call_at,
                data.calls_started_today,
                data.last_attempt_third,
                data.last_simulated,
            )?;
            Ok(Pet::from_saved(SavedPet {
                species: data.species,
                fullness: data.fullness,
                happiness: data.happiness,
                cleanliness: data.cleanliness,
                health: data.health,
                arrived_at: None,
                rehomed_at: migrated_rehomed_at(data.rehomed, data.last_simulated),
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
        3 => {
            let data: SaveData = serde_json::from_str(json).map_err(SaveError::Json)?;
            if data.version != 3 {
                return Err(SaveError::UnknownVersion(data.version));
            }
            validate_old_fields(
                data.fullness,
                data.happiness,
                data.cleanliness,
                data.health,
                data.rehomed_at.is_some(),
                data.sitter_started_at,
            )?;
            validate_training(
                data.rehomed_at.is_some(),
                data.sitter_started_at,
                data.call_expires_at,
                data.next_call_at,
                data.calls_started_today,
                data.last_attempt_third,
                data.last_simulated,
            )?;
            validate_stay_timestamps(data.arrived_at, data.rehomed_at)?;
            Ok(Pet::from_saved(SavedPet {
                species: data.species,
                fullness: data.fullness,
                happiness: data.happiness,
                cleanliness: data.cleanliness,
                health: data.health,
                arrived_at: data.arrived_at,
                rehomed_at: data.rehomed_at,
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
        other => Err(SaveError::UnknownVersion(other)),
    }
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
        // The JSON carries version 3, the stay timestamps and the
        // species by id only; the redundant `rehomed` bool is gone.
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"version\": 3"));
        assert!(json.contains("\"species\": \"dog\""));
        assert!(json.contains("\"arrived_at\": 1767254400"));
        assert!(json.contains("\"rehomed_at\": null"));
        assert!(!json.contains("\"rehomed\":"));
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
        assert_eq!(pet.arrived_at(), Some(T_08));
        assert!(pet.rehomed_at().is_some());
        assert_eq!(round_trip(&pet), pet);
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"rehomed_at\":"));
        assert!(!json.contains("\"rehomed\":"), "v3 stores no rehomed bool");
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
        // Version 3 is the current format (valid_json), so the first
        // unknown version above it is 4.
        let mut value = valid_json();
        value["version"] = serde_json::json!(4);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::UnknownVersion(4))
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
        // Health 0 without rehomed_at, and rehomed_at with health above 0.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        let mut value = valid_json();
        value["rehomed_at"] = serde_json::json!(T_08);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    /// A literal M4-format version 1 save, exactly as M4 wrote it.
    const V1_JSON: &str = r#"{
        "version": 1,
        "species": "dog",
        "fullness": 9000,
        "happiness": 8400,
        "cleanliness": 7800,
        "health": 9600,
        "rehomed": false,
        "sitter_started_at": null,
        "last_simulated": 1767256800
    }"#;

    #[test]
    fn v1_save_loads_with_old_fields_identical_and_defaults() {
        let pet = deserialize_pet(V1_JSON).unwrap();
        assert_eq!(pet.species(), DOG);
        assert_eq!(pet.fullness(), 9000);
        assert_eq!(pet.happiness(), 8400);
        assert_eq!(pet.cleanliness(), 7800);
        assert_eq!(pet.health(), 9600);
        assert!(!pet.is_rehomed());
        assert_eq!(pet.sitter_started_at(), None);
        assert_eq!(pet.last_simulated(), 1_767_256_800);
        // Stay timestamps were never stored in version 1.
        assert_eq!(pet.arrived_at(), None);
        assert_eq!(pet.rehomed_at(), None);
        // Migration defaults.
        assert_eq!(pet.training_points(), 0);
        assert_eq!(pet.call_expires_at(), None);
        assert_eq!(pet.next_call_at(), None);
        assert_eq!(pet.calls_started_today(), 0);
        assert_eq!(pet.call_day(), i64::MIN);
        assert_eq!(pet.last_attempt_third(), -1);
        // Deterministic seed: same bytes load to the same rng_state.
        assert_eq!(
            deserialize_pet(V1_JSON).unwrap().rng_state(),
            pet.rng_state()
        );
        // Then it schedules calls normally (lazy draw on an awake step).
        let mut pet = pet;
        let mut saw_schedule = false;
        for now in (1_767_256_800 + 60..=1_767_256_800 + 2 * DAY).step_by(60) {
            pet.advance_to(now, 0);
            if pet.next_call_at().is_some() || pet.is_call_active() || pet.calls_started_today() > 0
            {
                saw_schedule = true;
                break;
            }
        }
        assert!(saw_schedule, "migrated pet should draw a call");
    }

    /// A literal version 1 save of an already-rehomed pet.
    const V1_REHOMED_JSON: &str = r#"{
        "version": 1,
        "species": "dog",
        "fullness": 0,
        "happiness": 0,
        "cleanliness": 0,
        "health": 0,
        "rehomed": true,
        "sitter_started_at": null,
        "last_simulated": 1767256800
    }"#;

    #[test]
    fn v1_rehomed_save_loads_with_stand_in_rehomed_at() {
        let pet = deserialize_pet(V1_REHOMED_JSON).unwrap();
        assert!(pet.is_rehomed());
        assert_eq!(pet.health(), 0);
        assert_eq!(pet.last_simulated(), 1_767_256_800);
        // Arrival was never stored; the rehoming time is the
        // `last_simulated` stand-in, not the actual time.
        assert_eq!(pet.arrived_at(), None);
        assert_eq!(pet.rehomed_at(), Some(1_767_256_800));
        assert!(!pet.is_sitter_active());
        // The next save writes version 3 and round-trips.
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"version\": 3"));
        assert_eq!(round_trip(&pet), pet);
    }

    #[test]
    fn v1_save_with_training_field_is_rejected() {
        let mut value: serde_json::Value = serde_json::from_str(V1_JSON).unwrap();
        value["training_points"] = serde_json::json!(1);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Json(_))
        ));
    }

    #[test]
    fn v1_save_still_validates_old_fields() {
        let mut value: serde_json::Value = serde_json::from_str(V1_JSON).unwrap();
        value["health"] = serde_json::json!(0);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    #[test]
    fn v3_round_trip_preserves_training_state() {
        let mut pet = Pet::new(DOG, T_08);
        pet.advance_to(T_08 + 3 * HOUR, 0);
        assert!(pet.last_attempt_third() >= 0 || pet.next_call_at().is_some());
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"training_points\""));
        assert!(json.contains("\"rng_state\""));
        let restored = round_trip(&pet);
        assert_eq!(restored, pet);
        assert_eq!(restored.rng_state(), pet.rng_state());
        assert_eq!(restored.call_day(), pet.call_day());
    }

    /// A literal version 2 save, exactly as version 2 wrote it
    /// (with the `rehomed` bool and the training fields, and no
    /// stay timestamps).
    const V2_JSON: &str = r#"{
        "version": 2,
        "species": "dog",
        "fullness": 9000,
        "happiness": 8400,
        "cleanliness": 7800,
        "health": 9600,
        "rehomed": false,
        "sitter_started_at": null,
        "last_simulated": 1767256800,
        "training_points": 2,
        "call_expires_at": null,
        "next_call_at": null,
        "calls_started_today": 1,
        "call_day": -9223372036854775808,
        "last_attempt_third": 0,
        "rng_state": 12345
    }"#;

    /// A literal version 2 save of an already-rehomed pet.
    const V2_REHOMED_JSON: &str = r#"{
        "version": 2,
        "species": "dog",
        "fullness": 0,
        "happiness": 0,
        "cleanliness": 0,
        "health": 0,
        "rehomed": true,
        "sitter_started_at": null,
        "last_simulated": 1767256800,
        "training_points": 3,
        "call_expires_at": null,
        "next_call_at": null,
        "calls_started_today": 0,
        "call_day": -9223372036854775808,
        "last_attempt_third": 0,
        "rng_state": 6789
    }"#;

    #[test]
    fn v2_save_loads_with_training_state_and_no_stay_timestamps() {
        let pet = deserialize_pet(V2_JSON).unwrap();
        assert_eq!(pet.species(), DOG);
        assert_eq!(pet.fullness(), 9000);
        assert_eq!(pet.happiness(), 8400);
        assert_eq!(pet.cleanliness(), 7800);
        assert_eq!(pet.health(), 9600);
        assert!(!pet.is_rehomed());
        assert_eq!(pet.sitter_started_at(), None);
        assert_eq!(pet.last_simulated(), 1_767_256_800);
        assert_eq!(pet.training_points(), 2);
        assert_eq!(pet.call_expires_at(), None);
        assert_eq!(pet.next_call_at(), None);
        assert_eq!(pet.calls_started_today(), 1);
        assert_eq!(pet.call_day(), i64::MIN);
        assert_eq!(pet.last_attempt_third(), 0);
        assert_eq!(pet.rng_state(), 12_345);
        // Stay timestamps were never stored in version 2.
        assert_eq!(pet.arrived_at(), None);
        assert_eq!(pet.rehomed_at(), None);
        // The next save writes version 3 and round-trips.
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"version\": 3"));
        assert_eq!(round_trip(&pet), pet);
    }

    #[test]
    fn v2_rehomed_save_loads_with_stand_in_rehomed_at() {
        let pet = deserialize_pet(V2_REHOMED_JSON).unwrap();
        assert!(pet.is_rehomed());
        assert_eq!(pet.health(), 0);
        assert_eq!(pet.training_points(), 3);
        assert_eq!(pet.last_simulated(), 1_767_256_800);
        // Arrival was never stored; the rehoming time is the
        // `last_simulated` stand-in, not the actual time.
        assert_eq!(pet.arrived_at(), None);
        assert_eq!(pet.rehomed_at(), Some(1_767_256_800));
        assert!(!pet.is_sitter_active());
        assert!(!pet.is_call_active());
        assert_eq!(pet.next_call_at(), None);
        // The next save writes version 3 and round-trips.
        let json = serialize_pet(&pet).unwrap();
        assert!(json.contains("\"version\": 3"));
        assert_eq!(round_trip(&pet), pet);
    }

    #[test]
    fn v2_save_with_v3_timestamp_field_is_rejected() {
        // SaveDataV2 keeps `deny_unknown_fields`, so a version 2 file
        // carrying a version 3 field is not a version 2 save.
        let mut value: serde_json::Value = serde_json::from_str(V2_JSON).unwrap();
        value["arrived_at"] = serde_json::json!(1_767_254_400);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Json(_))
        ));
    }

    #[test]
    fn v2_training_inconsistencies_are_rejected() {
        // Both call fields set.
        let mut value: serde_json::Value = serde_json::from_str(V2_JSON).unwrap();
        value["call_expires_at"] = serde_json::json!(1_767_257_500);
        value["next_call_at"] = serde_json::json!(1_767_260_400);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Scheduled call while the sitter is active.
        let mut value: serde_json::Value = serde_json::from_str(V2_JSON).unwrap();
        value["sitter_started_at"] = serde_json::json!(1_767_254_400);
        value["next_call_at"] = serde_json::json!(1_767_258_000);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Active call while rehomed.
        let mut value: serde_json::Value = serde_json::from_str(V2_REHOMED_JSON).unwrap();
        value["call_expires_at"] = serde_json::json!(1_767_257_500);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    #[test]
    fn v3_training_inconsistencies_are_rejected() {
        // Both call fields set.
        let mut value = valid_json();
        value["call_expires_at"] = serde_json::json!(T_08 + 900);
        value["next_call_at"] = serde_json::json!(T_08 + HOUR);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Scheduled call while the sitter is active.
        let mut value = valid_json();
        value["sitter_started_at"] = serde_json::json!(T_08);
        value["next_call_at"] = serde_json::json!(T_08 + HOUR);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Active call while rehomed.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        value["rehomed_at"] = serde_json::json!(T_08);
        value["call_expires_at"] = serde_json::json!(T_08 + 900);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Count outside 0..=3.
        let mut value = valid_json();
        value["calls_started_today"] = serde_json::json!(4);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Scheduled call after the day's third.
        let mut value = valid_json();
        value["calls_started_today"] = serde_json::json!(3);
        value["next_call_at"] = serde_json::json!(T_08 + HOUR);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // last_attempt_third below -1.
        let mut value = valid_json();
        value["last_attempt_third"] = serde_json::json!(-2);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Active call expiring more than 15 minutes after last_simulated.
        let mut value = valid_json();
        value["call_expires_at"] = serde_json::json!(T_08 + 960);
        value["calls_started_today"] = serde_json::json!(1);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Scheduled call before last_simulated.
        let mut value = valid_json();
        value["next_call_at"] = serde_json::json!(T_08 - 60);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    #[test]
    fn v3_stay_timestamp_inconsistencies_are_rejected() {
        // `rehomed_at` set while health is above 0.
        let mut value = valid_json();
        value["rehomed_at"] = serde_json::json!(T_08);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Health 0 without `rehomed_at`.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // Rehomed before arriving.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        value["arrived_at"] = serde_json::json!(T_08 + HOUR);
        value["rehomed_at"] = serde_json::json!(T_08);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // A rehomed pet cannot have an active sitter.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        value["rehomed_at"] = serde_json::json!(T_08);
        value["sitter_started_at"] = serde_json::json!(T_08);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        // The legacy `rehomed` bool is not a version 3 field.
        let mut value = valid_json();
        value["rehomed"] = serde_json::json!(false);
        assert!(matches!(
            deserialize_pet(&value.to_string()),
            Err(SaveError::Json(_))
        ));
        // `rehomed_at` equal to `arrived_at` is allowed (the
        // stand-in migration can produce it), as is a migrated
        // rehomed pet with no arrival time.
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        value["rehomed_at"] = serde_json::json!(T_08);
        assert!(deserialize_pet(&value.to_string()).is_ok());
        let mut value = valid_json();
        value["health"] = serde_json::json!(0);
        value["arrived_at"] = serde_json::Value::Null;
        value["rehomed_at"] = serde_json::json!(T_08);
        assert!(deserialize_pet(&value.to_string()).is_ok());
    }

    #[test]
    fn every_state_round_trips_minute_by_minute_with_sitter_and_offsets() {
        let mut pet = Pet::new(DOG, T_08);
        let mut now = T_08;
        let mut saw_call = false;
        let mut saw_scheduled = false;
        let mut saw_three = false;
        // Five days; offset changes 0 -> +3600 -> -3600 -> +7200 -> 0.
        let offsets = [0i32, 3600, -3600, 7200, 0];
        let total_minutes = 5 * 24 * 60;
        for minute in 1..=total_minutes {
            let day_index = ((minute - 1) / (24 * 60)).min(offsets.len() - 1);
            let offset = offsets[day_index];
            now += 60;
            // Sitter periods: day 1 (minutes 1440..2880) and day 3.
            if minute == 1441 {
                assert_eq!(pet.start_sitter(now, offset), Ok(()));
                assert_eq!(round_trip(&pet), pet);
            }
            if minute == 2881 {
                assert_eq!(pet.end_sitter(now, offset), Ok(()));
                assert_eq!(round_trip(&pet), pet);
            }
            if minute == 4321 {
                assert_eq!(pet.start_sitter(now, offset), Ok(()));
                assert_eq!(round_trip(&pet), pet);
            }
            if minute == 5041 {
                assert_eq!(pet.end_sitter(now, offset), Ok(()));
                assert_eq!(round_trip(&pet), pet);
            }
            pet.advance_to(now, offset);
            assert_eq!(round_trip(&pet), pet, "after minute {minute}");
            // Normal care, awake only, keeping stats high.
            if Pet::is_awake_at(now, offset) && !pet.is_sitter_active() && !pet.is_rehomed() {
                if pet.fullness() < 85 * 120 {
                    let _ = pet.feed(now, offset);
                    assert_eq!(round_trip(&pet), pet, "after feed at minute {minute}");
                }
                if pet.happiness() < 85 * 120 && !pet.is_sick() {
                    let _ = pet.play(now, offset);
                    assert_eq!(round_trip(&pet), pet, "after play at minute {minute}");
                }
                if pet.cleanliness() < 90 * 120 {
                    let _ = pet.clean(now, offset);
                    assert_eq!(round_trip(&pet), pet, "after clean at minute {minute}");
                }
                if pet.is_sick() {
                    let _ = pet.medicine(now, offset);
                    assert_eq!(round_trip(&pet), pet, "after medicine at minute {minute}");
                }
            }
            saw_call |= pet.is_call_active();
            saw_scheduled |= pet.next_call_at().is_some();
            saw_three |= pet.calls_started_today() == 3;
        }
        assert!(!pet.is_rehomed(), "care should keep the pet alive");
        assert!(saw_call, "run should include an active call");
        assert!(saw_scheduled, "run should include a scheduled call");
        assert!(saw_three, "run should include a call count of 3");
    }
}
