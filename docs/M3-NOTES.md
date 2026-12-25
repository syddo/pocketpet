# M3: Save & catch-up

Status: **done**. The clippy failures listed below were fixed by
bundling the save fields into `SavedPet` (no `#[allow]`) and dropping
the unused `mut`, `TimeZone` import, and `offset` parameter. All gates
pass: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
and `cargo test` (54 passed). Save-after-every-action remains deferred
to M4 (no action buttons yet). The app was launched headlessly for 8 s
and ran without panicking; a click-to-quit / reopen check still needs
a human, as a terminal signal does not trigger the window-close path.
No push.

## Approved changes (from the plan review)

1. **Backwards clock in `advance_to` itself (SPEC §4).** If
   `now < last_simulated`, simulate nothing and set `last_simulated`
   to `now`. `now == last_simulated` remains a no-op. The old M2 test
   `backwards_clock_is_a_no_op` was updated/replaced.
   - *Active-sitter implication:* if `now` is before
     `sitter_started_at`, nothing simulates and the sitter stays
     active — this save is **not** corrupt and must not be rejected.
     Re-advancing re-enters the frozen window from before the sitter
     start; every step still starts before the sitter expiry, so the
     stats stay frozen. Covered by
     `backwards_clock_before_sitter_start_keeps_sitter_frozen`.
   - *Corollary (literal SPEC §4):* re-advancing from a rewound
     `last_simulated` replays minutes from the already-decayed stats,
     decaying once more — stats are not restored. Tests assert the
     extra single-minute decay (`fullness - 16`) instead of equality
     with the pre-rewind snapshot.
2. **Minimal app wiring is OK:** call `advance_to` while running and
   before every save. Done (per-frame in `main`, and `storage::save`
   advances before writing). Save-after-every-action is not done
   yet because there are no action buttons until M4.
3. **No save file = new pet, no error message.** Done.
4. **Unique `.bak` names** so none is overwritten. Done (timestamp in
   nanoseconds, plus a `-1`, `-2`, … fallback if the name exists).
5. **Unreadable save: show a message and don't save over it.** Done:
   `LoadOutcome.save_blocked` suppresses all saving for the session
   (also when the `.bak` rename fails, and when no app-data dir exists).
6. **Flush temp file to disk before renaming.** Done: `write_all`,
   then `sync_all`, then rename.
7. **Check macroquad 0.4.16 source for intercepting window close.**
   Done: `prevent_quit()` + poll `is_quit_requested()`; the loop saves
   then breaks, and returning from `main` quits.
8. **File tests use a temp folder, never the real save.** Done
   (`TempDir` in `crates/pet-app/src/storage.rs`).

Scope kept: no M4 UI (bars/buttons), no training, no new sprites.

## What's done

- `pet-core`:
  - `crates/pet-core/src/save.rs` (new): JSON save format, `version: 1`
    only. Serialises species id, all four stats, `rehomed`,
    `sitter_started_at`, `last_simulated`. Deserialisation rejects
    unknown versions, unknown species, missing/wrong-typed fields,
    unknown fields, out-of-range stats, and inconsistent states
    (health 0 iff `rehomed`; a rehomed pet cannot have a sitter).
    No file I/O, no clock. `Pet::from_save_parts` added for this.
  - `crates/pet-core/src/species.rs`: `Species` serde by `id`
    (`"dog"`; unknown ids rejected), looked up against `DOG` only.
  - `crates/pet-core/src/pet.rs`: `advance_to` backwards-clock rewind
    per above.
  - Dependencies: `serde` (derive) + `serde_json`.
- `pet-app`:
  - `crates/pet-app/src/storage.rs` (new): OS app-data folder via
    `directories` (`ProjectDirs::from("", "", "Pocket Pet")`,
    `data_dir()`), file `pocket-pet.json`; `now_unix_and_offset()` via
    `chrono` (`Local::now()`); `load()` with catch-up via
    `advance_to`; atomic `save()` (temp file in the same folder →
    `sync_all` → rename, temp cleaned up on error).
  - `crates/pet-app/src/main.rs`: loads on startup, advances every
    frame, saves every 60 s and on quit request, on-screen message
    banner dismissed with a left click.
  - Dependencies: `chrono`, `directories`, `pet-core`.
- Tests: 35 in `pet-core` (incl. save round-trips, catch-up equality
  vs minute-by-minute, sitter-expiry catch-up, backwards clock on
  load, rejection cases), 10 in `pet-app` (incl. missing/corrupt/
  unknown-version/unreadable saves, unique `.bak`s, no leftover temp
  files), 9 in `pet-art`. **54 passed, 0 failed.**

## Failing checks

- `cargo clippy --all-targets -- -D warnings` fails:
  - `pet-core`: `clippy::too_many_arguments` on
    `Pet::from_save_parts` (8 args, limit 7) at
    `crates/pet-core/src/pet.rs:82`.
  - `pet-app` warnings (also fatal under `-D warnings`):
    - `crates/pet-app/src/main.rs:89`: `let mut outcome` — `mut` not needed.
    - `crates/pet-app/src/storage.rs:10`: unused import `TimeZone`.
    - `crates/pet-app/src/storage.rs:59`: unused `offset` parameter in
      `new_pet_outcome`.
- `cargo fmt --check`: passes.
- `cargo test`: passes (54 tests).

## What's left

1. Fix the clippy failures above (e.g. bundle the save parts into a
   struct or add a justified `#[allow]` for `from_save_parts`; drop
   the unused `mut` / import / parameter), then re-run
   `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
   and `cargo test`.
2. Save after every player action — deferred until M4 adds the
   buttons/keyboard actions.
3. Manually run the app: quit and reopen and confirm the pet has
   moved on correctly (currently only covered by unit tests).
4. Tick the M3 boxes in `docs/MILESTONES.md` once the above is done.

## Unrelated state

- `docs/HANDOFF.md` had a pre-existing uncommitted local modification
  before M3 work began. It was deliberately **left out** of this
  commit and remains modified in the working tree.
