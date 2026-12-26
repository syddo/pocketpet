# M5 plan — Training (revised)

Nothing implemented yet. One commit per step.

## Decisions — approved, SPEC updated

1. Save version 2 with version 1 still loading: approved. SPEC §4 amended
   (version 2 for writes, version 1 loads as the same pet, only 1 and 2
   known).
2. An active call ends immediately (no penalty) when the sitter starts, the
   pet falls asleep, becomes sick, or is rehomed: approved. SPEC §3 amended.
3. Seed from creation minute for new pets: approved. Thirds, the −5
   happiness rule, and the field list below refine SPEC §3/§4.

## Save format: version 2, version 1 still loads

`SAVE_VERSION` becomes 2 for writes. Version 1 is parsed by a separate
old-format struct (same fields as today, `deny_unknown_fields`); a
version-1 file is never treated as corrupt, backed up, or reset. All
existing fields (`species`, `fullness`, `happiness`, `cleanliness`,
`health`, `rehomed`, `sitter_started_at`, `last_simulated`) are carried
over unchanged, and the same range/consistency validation applies.

New training fields, added to `Pet`, `SavedPet`, and the v2 `SaveData`:

| Field | Type | Meaning / invariant |
|---|---|---|
| `training_points` | `u32` | +1 per answered call; no upper bound. |
| `call_expires_at` | `Option<i64>` | `Some` iff a call is active. Minute-aligned, `last_simulated < expires <= last_simulated + 900` (call started within the last 15 min). Mutually exclusive with `next_call_at`. |
| `next_call_at` | `Option<i64>` | Next scheduled attempt, minute-aligned, `> last_simulated`. `None` while a call is active, at night, after the day's third attempt, or while the sitter is active (starting the sitter clears it; drawn again on resume). |
| `calls_started_today` | `u32` | 0..=3, calls started on the day named by `call_day`. |
| `call_day` | `i64` | Local-day serial `(local_time).div_euclid(86400)` that `calls_started_today` belongs to. `i64::MIN` = uninitialised. Reset only when a step's local day is *strictly greater* (forward), never on a backward local-day change. |
| `last_attempt_third` | `i64` | Key of the most recent attempt's third, `local_day * 3 + third_index` (0, 1, 2); `-1` = none yet. Lets resume drawing avoid a second attempt in a third that already had one. |
| `rng_state` | `u64` | State of the deterministic PRNG in `pet-core`. Any value is valid (the generator must handle 0). |

V2 validation also rejects: both call fields set; a call field set while
rehomed or while the sitter is active; `calls_started_today` outside 0..=3;
a scheduled call with `calls_started_today == 3`; `last_attempt_third`
below `-1` or not of the form `day * 3 + index` with index in 0..=2.
An active call with `calls_started_today == 0` is *not* rejected: a
forward UTC-offset (time zone) jump can move local time into a new local
day and reset the count mid-call, so that state is legitimate. A test
saves and loads exactly that state.

**Version-1 migration** (in `deserialize_pet`, after old-field validation):
`training_points = 0`, `call_expires_at = None`, `next_call_at = None`,
`calls_started_today = 0`, `call_day = i64::MIN` (uninitialised, so the
first `advance_to` sets it from the real local day), `last_attempt_third = -1`.
`rng_state` is a deterministic mix
(splitmix64-style finaliser) of the saved data only — species id,
`last_simulated`, the four stats, `rehomed`, and `sitter_started_at` — no
clock read, no app input. No call is drawn at load or at midnight: the
first call comes only from the `step_minute` lazy-draw rule below, on a
later awake step (and `next_call_at` stays `None` at night).

**New pets:** `Pet::new` seeds `rng_state` from the creation minute
(floored `last_simulated`) mixed with the species, as approved; new
fields start at 0/`None`, `call_day = i64::MIN`, `last_attempt_third = -1`.
A test-only constructor sets a fixed seed so tests can pin call times
exactly.

## Call scheduling (step 1)

- Small deterministic PRNG in `pet-core`, state on `Pet`; no new dependency.
  Drawing happens in `step_minute` and in the resume paths that end a
  frozen period (`end_sitter`, the 14-day-expiry step), always from the
  pet's current state, so live play and catch-up agree.
- Awake window 08:00–22:00 local is split into three 280-minute thirds:
  08:00–12:40, 12:40–17:20, 17:20–22:00. Exactly one attempt per third,
  at a seeded random minute inside that third. The attempt fires after
  that minute's decay, using post-decay stats.
- **Lazy draw in `step_minute` (the first-call rule):** when the step's
  minute is awake, the pet is not rehomed, no sitter is active, no call
  is active, `next_call_at` is `None`, `calls_started_today < 3`, and the
  current third's key (`local_day * 3 + third_index`) is greater than
  `last_attempt_third`, draw a minute strictly later than the current
  minute and inside the current third (if one remains; if the current
  minute is the third's last minute, draw nothing and leave
  `next_call_at` as `None`). This is the only way a new day or a migrated
  save gets its first call — no draw at load, at midnight, or in a
  special first-step path, and `next_call_at` stays `None` at night.
  Drawing does not check sick/stats; eligibility is checked when the
  attempt fires.
- Eligibility at the attempt minute: awake, not sick, not rehomed, not
  with the sitter, fullness/happiness/cleanliness all > 50. Ineligible =
  missed, no penalty, no second attempt that third, and no making it up
  in a later third (the later third gets only its own one attempt).
  Catch-up steps consume each third's attempt exactly once, at its
  scheduled minute — nothing is back-filled.
- A started call lasts 15 minutes (`call_expires_at = start + 900`),
  expires with no penalty, and increments `calls_started_today`. When an
  attempt resolves, the next third's attempt is drawn immediately (or
  `None` after the third third / at night, where the lazy-draw rule
  above draws the next day's first call on the first awake step).
  Every attempt records `last_attempt_third`. No scheduling while
  rehomed.
- **Sitter:** `start_sitter` (after catch-up) cancels any active call and
  clears `next_call_at`. Steps stay frozen while active. On resume —
  `end_sitter`, or the step that ends the 14-day frozen period — draw the
  next call for the current third, unless that third already had an
  attempt (`last_attempt_third`), in which case draw for the next third
  (or `None` if there is none). Nothing is drawn while frozen.
- **Daily limit, including timezone changes:** the single scheduling
  helper refuses to draw whenever `calls_started_today == 3`, with no
  exception for a changed UTC offset. The count resets only when a
  step's local day is strictly greater than `call_day` (forward into a
  new local day); a backward local-day change leaves count and `call_day`
  untouched and suppresses new draws until local time moves forward past
  `call_day` again. So 3 started calls can never become a 4th by
  travelling, whatever the offset sequence.
- **Active call mid-call changes:** sitter start cancels it immediately
  in `start_sitter` (after catch-up). In a step, an active call ends
  when the step starts asleep, when the pet is sick after decay, or when
  the pet is rehomed after decay — no penalty, no point, next third
  drawn (except at 22:00, where there is none). Merely dropping a stat
  to ≤ 50 does *not* cancel it. Expiry is handled when the step covering
  the last active minute completes, so Train succeeds only while
  `now < call_expires_at`.

## Steps — one commit each

1. **PRNG + call scheduling in `pet-core`.** Fields on `Pet`/`SavedPet`
   (and on `SaveData`, still version 1 for now, so round-trips preserve
   them; the version bump and migration are step 2), accessors, third
   scheduling, eligibility, expiry, cancellation as above, test-only
   fixed-seed constructor. Tests: eligibility, one
   attempt per third, daily limit, expiry, missed call, sitter clears
   `next_call_at` and draws on resume (current third, and next-third
   fallback when the current third already attempted), each cancellation
   trigger, fixed-seed exact times, offset changes never allowing a 4th
   call, second-by-second vs one big `advance_to`, a cared-for pet gets
   exactly one attempt in every third for several days in a row (count
   attempts per third, including missed ones, over consecutive days).
2. **Save version 2 + v1 migration.** V1/V2 structs, migration defaults
   and deterministic seed, `SAVE_VERSION = 2`, all validation above.
   Update existing tests that assumed version 1 / `2` unknown. Tests:
   v2 round-trip preserves training state; a hand-written v1 JSON loads
   with every old field identical and then schedules calls normally;
   v1 with extra training fields rejected; version 3+ and corrupt JSON
   still rejected (storage backs them up, never overwrites — existing
   `storage.rs` tests cover this, plus a v3-specific case).
   **Every-state round-trip:** drive one pet minute-by-minute for
   several simulated days, including sitter periods (start, "I'm home",
   and a 14-day expiry is covered by the existing sitter test) and UTC
   offset changes mid-run (e.g. 0 → +3600 → −3600 → +7200), keeping the
   pet alive with the normal care actions; after *every* minute (and
   after each action), assert `deserialize_pet(&serialize_pet(&pet)) ==
   pet` — including states with an active call, a scheduled call, a
   sitter, and a call count of 3.
3. **`Pet::train`.** Catch up first. Refuse asleep, rehomed, or sitter.
   During a call: +1 point, call ends, next third drawn. Otherwise
   (including sick, awake): happiness −5 points = 600 units, clamped at
   0 (`clamp_stat`), distinct "not calling" outcome for the UI. Never
   touches health. Tests: both outcomes, refusals, sick-but-awake,
   happiness clamped at 0 from below 5, health/rehoming unchanged.
4. **Sprites.** `assets/dog/{calling,confused,sit}.sprite`, 24×24, 2
   frames each; add to the parse test in `main.rs`.
5. **UI: Train button, priority, prompts.** Train button + `T` key,
   reusing the sitter row (sitter left, Train right); persist after
   Train. Priority per SPEC §6: `rehomed > sitter > asleep > calling >
   eating > sick > confused > sit > idle`. Calling: calling animation +
   visible prompt. Not-calling Train: brief confused animation + one-line
   hint. Sit: only at ≥3 points and when otherwise idle, on a UI timer.
   Tests: priority, button rects/hit-testing.
6. **Verification.** `cargo fmt --check`,
   `cargo clippy --all-targets -- -D warnings`, `cargo test`; manual
   check: call appears, Train works, quit/reopen keeps points and call
   schedule. No death wording in any new text, art, or code names — use
   rehoming/farewell-card wording only (grep new code for it).

## Decisions

- Seed from creation minute: **approved** (new pets).
- Version bump to 2 with v1 loading: **approved**; SPEC §4 amended.
- Active-call cancellation on sitter/asleep/sick/rehomed: **approved**;
  SPEC §3 amended.


