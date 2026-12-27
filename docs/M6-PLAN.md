# M6 plan: rehoming and tuning

One commit per step. After each: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`. No new
dependencies. `pet-core` still never reads the clock; tests use fixed
times/seeds and never touch the real save.

## Save format / SPEC changes

- **New save version 3.** `Pet` gains `arrived_at: Option<i64>` and
  `rehomed_at: Option<i64>`, needed to show "how long it stayed" —
  neither time is stored today. **`rehomed` is derived from
  `rehomed_at` (`is_some()`), not stored separately**: this is
  compatible because v3 is a new format — it drops the redundant
  `rehomed` bool and stores only `rehomed_at`; v1/v2 keep their bool
  and are migrated by converting it. `Pet` keeps only `rehomed_at`;
  the three core tests that set `pet.rehomed = true` set
  `pet.rehomed_at = Some(T_08)` instead. Invariant: health 0 ⇔
  `rehomed_at.is_some()`, and a rehomed pet cannot have a sitter.
  - New pets: `arrived_at = Some(floored minute of welcome)`,
    `rehomed_at = None`. `rehomed_at` is set once, at `step_start + 60`
    of the minute step that drops health to 0; later steps never
    move it.
  - v1 and v2 saves still load as the same pet. Migration sets
    `arrived_at = None`; a migrated already-rehomed pet gets
    `rehomed_at = Some(last_simulated)` — a **stand-in, not the
    actual rehoming time**, only to keep the invariant; it must be
    commented as such in `save.rs`. Such pets show the farewell card
    without a stay duration (arrival time is genuinely unknown);
    pets welcomed after v3 show the duration. The next save writes
    v3. Corrupt/unknown-version handling (`.bak`, never overwritten)
    is unchanged. Back up the real save before the first release
    run that writes v3.
- **No SPEC change** if rate tuning stays inside the §3 reference
  case (hungry ~9 h, sick 40–46 h, rehomed 65–72 h with no care).
  Going outside that case needs a SPEC amendment first.

## Steps

1. **Verify the last M5 box.** Calling animation + `CALL_PROMPT`
   already exist in `main.rs`/`ui.rs`; confirm by hand that a call is
   clearly visible, tick the M5 box. Docs-only unless a gap is found.

2. **Stay timestamps + save v3 (merged, one change).** Steps 2 and 3
   below are done together, in this order: `pet.rs`, then `save.rs`,
   then tests. They are merged because v3 cannot be written or
   validated without the new `Pet`/`SavedPet` fields and getters, and
   removing the `rehomed` bool from `Pet` breaks `save.rs` until v3
   (and its v1/v2 migrations) replaces it — splitting them would
   leave an intermediate state that does not compile or cannot round-
   trip a rehomed pet. The merged step is one commit.

   - **`pet-core`: stay timestamps.** Add `arrived_at` / `rehomed_at`
     to `Pet`, `SavedPet`, `from_saved`, and getters; remove the
     `rehomed` bool everywhere in core, deriving `is_rehomed()` from
     `rehomed_at.is_some()`; set the timestamps in `Pet::new` / the
     health-0 step in `step_minute`. Tests: set on creation,
     `rehomed_at` frozen once set, survives further `advance_to`.
   - **Save v3.** `SAVE_VERSION = 3`; rename current `SaveData` to
     `SaveDataV2` (preserved, `deny_unknown_fields` as before), add
     v3 `SaveData` with `arrived_at` / `rehomed_at` and **no
     `rehomed` bool**, validate health 0 ⇔ `rehomed_at.is_some()` and
     timestamp ordering, migrate v1/v2 as above (commenting the
     stand-in). Tests: round-trip, v1 and v2 (live and rehomed)
     load, version 4 rejected, inconsistent timestamps rejected.

3. **Debug-only save file + fast-forward.** First, debug builds use
   a separate save file so fast-forward never touches the real one:
   duplicate `SAVE_FILE_NAME` under `#[cfg(debug_assertions)]`
   (`"pocket-pet-debug.json"`) / `#[cfg(not(debug_assertions))]`
   (`"pocket-pet.json"`) in `storage.rs`; `.bak`/`.tmp` names derive
   from it automatically, and a debug run starts fresh. Then, pure
   helper (tested): held-key elapsed real seconds → simulated
   seconds at 1 s = 1 h. In the loop, under
   `#[cfg(debug_assertions)]` only, while `LeftShift` is held,
   accumulate an offset added to `now` for `advance_to`, actions and
   saves (same minute-step path, so calls/sitter rules are
   unchanged). Release builds compile the path out; verify with
   `cargo build --release`. The debug save can hold future
   timestamps after fast-forward (`last_simulated` ahead of the
   real clock); a later real-time run would only rewind
   `last_simulated` while keeping the fast-forwarded stats, so
   **delete `pocket-pet-debug.json` between runs**.

4. **Farewell-card helpers (`pet-app/src/ui.rs`).** Pure, tested:
   panel rect, "Welcome a new pet" button rect + hit-testing, and a
   stay-duration formatter: ≥ 24 h → `"3 days, 2 h"` (singular
   `"1 day, 5 h"`; hours omitted when 0); < 24 h → hours and minutes
   (each omitted when 0), e.g. `"9 h, 30 min"`, `"5 h"`, `"45 min"`.
   No drawing yet. The Welcome rect must sit in the free middle band
   (y < 90, above the sitter/Train row at y 90 and the care buttons
   at y 108), e.g. x 41, y 68, 78 × 14; a test asserts it overlaps
   none of the care, sitter or Train rects.

5. **Farewell card in `main.rs`.** When `pet.is_rehomed()`
   (including after catch-up on load), draw the card panel in the
   middle band with the existing happy `rehomed` sprite, the stay
   duration (omitted when unknown), and only the Welcome button;
   suppress care/sitter/train input. Welcome requires a **fresh
   click**: track whether the card was already drawn last frame and
   ignore Welcome input until then, so the click in flight when the
   pet rehomed (or any click already pressed) cannot dismiss the
   card. Clicking Welcome replaces the pet with
   `Pet::new(DOG, now)` and persists immediately (no confirmation,
   as SPEC does not require one). Hand-test (debug build, fast-forward,
   fresh debug save): rehome, card shows, the click in flight does
   not welcome a new pet, a fresh click does, quit/reopen keeps the
   new pet.

6. **Play through and tune for feel.** Debug build (debug save
   file) + fast-forward: no-care run and cared-for runs. Tune
   `DOG` rates in `species.rs` for feel — e.g. how quickly neglect
   is noticed, how long sick lasts, how forgiving recovery is —
   **within** the §3 reference-case ranges (hungry ~9 h, sick
   40–46 h, rehomed 65–72 h with no care). List old → new value per
   change. The existing reference-case test is the guard — do not
   weaken it; if the desired feel needs a range changed, stop and
   ask for a SPEC amendment first. Tick the three M6 boxes.

## Excluded

Cat choice (M7), installers (M8), Train-spam cooldown (future).
Rehoming / farewell wording only — no other wording.
