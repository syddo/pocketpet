//! Save-file locations and I/O (SPEC section 4). All file I/O lives
//! here; `pet-core` only knows the JSON format. Tests use a temporary
//! folder, never the real app-data folder.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Local;
use pet_core::{deserialize_pet, serialize_pet, Pet, DOG};

/// File name inside the OS app-data folder. Debug builds use a separate
/// file so fast-forward never touches the real save.
#[cfg(debug_assertions)]
pub const SAVE_FILE_NAME: &str = "pocket-pet-debug.json";
#[cfg(not(debug_assertions))]
pub const SAVE_FILE_NAME: &str = "pocket-pet.json";

/// The OS app-data folder for this app, via `directories`.
pub fn app_data_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Pocket Pet").map(|dirs| dirs.data_dir().to_path_buf())
}

/// Current local time as `(Unix seconds, UTC offset in seconds)`, the
/// pair `pet-core` expects. The app is the only clock reader.
pub fn now_unix_and_offset() -> (i64, i32) {
    let now = Local::now();
    (now.timestamp(), now.offset().local_minus_utc())
}

fn save_path(dir: &Path) -> PathBuf {
    dir.join(SAVE_FILE_NAME)
}

/// A name that does not yet exist in `dir`, derived from the current
/// time, so backups and temp files never overwrite each other.
fn unique_path(dir: &Path, base: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut candidate = dir.join(format!("{base}.{nanos}"));
    let mut suffix = 1;
    while candidate.exists() {
        candidate = dir.join(format!("{base}.{nanos}-{suffix}"));
        suffix += 1;
    }
    candidate
}

/// Result of loading the save at startup.
pub struct LoadOutcome {
    /// The pet to play with: loaded and caught up, or a new pet.
    pub pet: Pet,
    /// On-screen message to show until dismissed with a click.
    pub message: Option<String>,
    /// True when the existing save could not be read or moved aside:
    /// saves must not overwrite it this session.
    pub save_blocked: bool,
}

fn new_pet_outcome(now: i64) -> LoadOutcome {
    LoadOutcome {
        pet: Pet::new(DOG, now),
        message: None,
        save_blocked: false,
    }
}

/// Load the save in `dir`, catching up to `now` via `advance_to`.
/// A missing file is a new pet with no message; a corrupt or
/// unknown-version file is renamed to a unique `.bak` and reported;
/// a file that cannot be read is reported and blocks all saving.
pub fn load(dir: &Path, now: i64, offset: i32) -> LoadOutcome {
    let path = save_path(dir);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return new_pet_outcome(now);
        }
        Err(err) => {
            return LoadOutcome {
                pet: Pet::new(DOG, now),
                message: Some(format!(
                    "Your save could not be read ({err}), so it was left untouched. \
                     Start fresh this time; nothing was saved over it."
                )),
                save_blocked: true,
            };
        }
    };
    match deserialize_pet(&text) {
        Ok(mut pet) => {
            pet.advance_to(now, offset);
            LoadOutcome {
                pet,
                message: None,
                save_blocked: false,
            }
        }
        Err(err) => {
            let bak = unique_path(dir, &format!("{SAVE_FILE_NAME}.bak"));
            match fs::rename(&path, &bak) {
                Ok(()) => LoadOutcome {
                    pet: Pet::new(DOG, now),
                    message: Some(format!(
                        "Your save could not be read ({err}), so it was moved to \
                         {} and a new pet was started.",
                        bak.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| bak.display().to_string())
                    )),
                    save_blocked: false,
                },
                Err(rename_err) => LoadOutcome {
                    pet: Pet::new(DOG, now),
                    message: Some(format!(
                        "Your save could not be read ({err}) and could not be moved \
                         aside ({rename_err}), so it was left untouched. Start fresh \
                         this time; nothing was saved over it."
                    )),
                    save_blocked: true,
                },
            }
        }
    }
}

/// Catch up to `now` first, then write `pet` atomically: temp file in
/// the same folder, flushed to disk, then renamed over the save.
pub fn save(dir: &Path, pet: &mut Pet, now: i64, offset: i32) -> std::io::Result<()> {
    pet.advance_to(now, offset);
    let json = serialize_pet(pet).expect("serialising a pet cannot fail");
    fs::create_dir_all(dir)?;
    let temp = unique_path(dir, &format!("{SAVE_FILE_NAME}.tmp"));
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, save_path(dir))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A fresh folder under the system temp dir, removed on drop.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "pocket-pet-storage-test-{}-{nanos}-{n}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const T_08: i64 = 1_767_254_400;
    const HOUR: i64 = 3600;

    #[test]
    fn missing_save_is_a_new_pet_with_no_message() {
        let dir = TempDir::new();
        let outcome = load(dir.path(), T_08, 0);
        assert_eq!(outcome.pet, Pet::new(DOG, T_08));
        assert_eq!(outcome.message, None);
        assert!(!outcome.save_blocked);
    }

    #[test]
    fn saved_pet_loads_back_caught_up() {
        let dir = TempDir::new();
        let mut pet = Pet::new(DOG, T_08);
        pet.advance_to(T_08 + 3 * HOUR, 0);
        save(dir.path(), &mut pet, T_08 + 3 * HOUR, 0).unwrap();
        // No temp file is left behind.
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(entries.len(), 1);

        let outcome = load(dir.path(), T_08 + 5 * HOUR, 0);
        assert_eq!(outcome.message, None);
        assert!(!outcome.save_blocked);
        let mut expected = Pet::new(DOG, T_08);
        expected.advance_to(T_08 + 5 * HOUR, 0);
        assert_eq!(outcome.pet, expected);
    }

    #[test]
    fn corrupt_save_becomes_a_unique_bak_and_starts_fresh() {
        let dir = TempDir::new();
        for _ in 0..2 {
            fs::write(save_path(dir.path()), "{not json").unwrap();
            let outcome = load(dir.path(), T_08, 0);
            assert!(outcome.message.is_some());
            assert!(!outcome.save_blocked);
            assert_eq!(outcome.pet, Pet::new(DOG, T_08));
            assert!(!save_path(dir.path()).exists());
        }
        let baks: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name().to_string_lossy().ends_with(".json.bak")
                    || e.file_name().to_string_lossy().contains(".bak.")
            })
            .collect();
        assert_eq!(baks.len(), 2, "each corrupt save gets its own .bak");
        // Saving again after the backup is safe.
        let mut pet = Pet::new(DOG, T_08);
        save(dir.path(), &mut pet, T_08, 0).unwrap();
        assert!(save_path(dir.path()).exists());
    }

    #[test]
    fn unknown_version_is_backed_up_like_a_corrupt_save() {
        let dir = TempDir::new();
        let mut pet = Pet::new(DOG, T_08);
        save(dir.path(), &mut pet, T_08, 0).unwrap();
        let mut json = fs::read_to_string(save_path(dir.path())).unwrap();
        json = json.replace("\"version\": 3", "\"version\": 99");
        fs::write(save_path(dir.path()), json).unwrap();
        let outcome = load(dir.path(), T_08, 0);
        assert!(outcome.message.is_some());
        assert!(!outcome.save_blocked);
        assert!(!save_path(dir.path()).exists());
    }

    #[test]
    fn unreadable_save_is_reported_and_never_overwritten() {
        let dir = TempDir::new();
        // A directory where the file should be cannot be read as text.
        fs::create_dir(save_path(dir.path())).unwrap();
        let outcome = load(dir.path(), T_08, 0);
        assert!(outcome.message.is_some());
        assert!(outcome.save_blocked);
        assert!(save_path(dir.path()).is_dir(), "left untouched");
    }
}
