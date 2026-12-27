# Handoff: Pocket Pet, M6 (27 Dec 2026)

## Read first
AGENTS.md, docs/SPEC.md (saving, rehoming), docs/M6-PLAN.md, docs/MILESTONES.md

## Done
- M5 complete; last box ticked (`baa06b8`).
- M6 debug fast-forward (F1, 1 s = 1 h) with separate `pocket-pet-debug.json` (`b56b221`).
- M6 stay timestamps + save v3, merged into one change. Muse reports fmt, clippy,
  release build and tests green (25 pet-app, 9 pet-art, 69 pet-core).

## Check before doing anything else
The stay timestamps + save v3 change was **not yet committed** at last report.
Run `git status`.

1. Back up the real `pocket-pet.json` (release runs upgrade it to v3, which older builds can't read).
2. `cargo run --bin pet-app`: debug pet should load, then survive quit and reopen.
3. Commit:

        git add docs/M6-PLAN.md crates/pet-core/src/pet.rs crates/pet-core/src/save.rs crates/pet-app/src/storage.rs
        git commit -m "M6: stay timestamps and save v3"

## Remaining in M6
Confirm numbering against docs/M6-PLAN.md.
1. Farewell-card helpers in `ui.rs` (panel, Welcome button, stay duration).
2. Farewell card in `main.rs`. Check by eye that the button doesn't cover the dog or duration.
3. Play through with fast-forward and tune within the §3 ranges.

## Loose ends
- `pocket-pet.json` is untracked in the repo root: find out if it's the real save,
  and add `pocket-pet*.json*` to `.gitignore`.
- Update the plan to say F1 toggle, not hold LeftShift (if not already done).
- Delete the debug save between fast-forward runs if the pet seems frozen.
- macOS CI from M4 was still pending when last noted.
- Later: Train-spam cooldown; redo sprites.

## Commands
- Test pet: `cargo run --bin pet-app`
- Real pet: `cargo run --release --bin pet-app`

## Working with Muse
- Use `muse-glimmer-1.5-96k`, thinking **medium**, fresh session per step.
- Say what to read, what to change, and when to stop. Report without committing.
- If it compacts: re-read the plan and check `git diff` before continuing.