# Pocket Pet: Handoff (26 Dec 2026)

## Next goal
M6: Rehoming and tuning (farewell card, new pet, debug-only fast-forward, tuning playthrough).

## M5 commits
- `0e70efd` M5 step 1: PRNG and call scheduling in pet-core
- `b7ab969` M5 step 2: save version 2 with v1 migration
- `11699ef` M5 step 3: Pet::train
- `e07d634` M5 step 4: calling, confused and sit dog sprites
- `bf0b6e9` M5 step 5: Train button, priority, call prompt and sit

## Status
- M5 steps 1–5 done; five of six M5 boxes ticked in `docs/MILESTONES.md`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- Future enhancement noted: spamming Train — consider a cooldown or stronger consequence.

## Still unchecked
- M5: a calling pet is clearly visible on screen while a call is active (manual check, M5 step 6; also manual quit/reopen check for points and call schedule).
- M6, M7 and M8: all boxes.
