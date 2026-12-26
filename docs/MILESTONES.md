# Pocket Pet: Milestone plan

Do one milestone per session. A milestone is done when every box passes, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` are clean, and the work is committed.

Repository setup (workspace and CI) happens first, using the setup prompt.

## M0: Art spike
- [ ] `pet-art` parses sprite and palette files, with tests for bad input.
- [ ] `cargo run -p pet-art --bin render -- <file>` writes a PNG scaled 10x.
- [ ] Idle dog, 2 frames. **You** judge it: does it look like a dog?

Stop here if it does not. Try the other model, 16 x 16, or a simpler creature.

## M1: Window
- [ ] 160 x 144 canvas, integer scaling, letterboxing.
- [ ] Idle dog animates and stays sharp when the window is resized.

## M2: Pet logic
- [ ] All rules and actions from SPEC section 3 in `pet-core`.
- [ ] Tests for the reference case, each refusal, clamping and the sleep boundaries.
- [ ] Pet sitter rules: start refusals (sick, rehomed, already active), frozen stats and refused care actions while active, ending with "I'm home", and automatic expiry after 14 days.
- [ ] Tests for the sitter: each start refusal, freezing, manual end, and the 14-day expiry across a catch-up (steps before expiry frozen, normal simulation resuming from the expiry moment).

## M3: Save and catch-up
- [x] Save and load as in SPEC section 4.
- [x] Tests: catch-up equals minute-by-minute ticking, clock going backwards, corrupt file.

## M4: Playable
- [x] Stat bars, four buttons, keyboard shortcuts.
- [x] Remaining animations drawn and shown for the right states.
- [x] Pet sitter button and "I'm home" (key S), with confirmation to start, and sitter art shown while sitter mode is active.
- [x] Quit, reopen, and the pet has moved on correctly.

## M5: Training
- [x] Calls from SPEC section 3: eligible only when awake, not sick, not rehomed, not with the sitter, and fullness, happiness and cleanliness all above 50; at most 3 calls a day; a call lasts 15 minutes and expires with no penalty; call times from a seeded generator stored in the save.
- [x] "Train" button (key T): during a call, +1 training point and the call ends; otherwise happiness -5, confused animation and a one-line hint. Refused when asleep, rehomed or with the sitter. Training never affects health and never makes the pet leave.
- [x] At 3 training points the pet learns "sit" and performs it now and then when idle.
- [x] Tests for call conditions, the daily limit, expiry, both Train outcomes, Train refusals, and catch-up equality (live play and catch-up give the same calls).
- [x] Calling, confused and sit sprites, with animation priority as in SPEC section 6.
- [ ] A calling pet is clearly visible on screen while a call is active.

## M6: Rehoming and tuning
- [ ] Farewell card and welcoming a new pet.
- [ ] Debug-only fast-forward (1 second = 1 hour), absent from release builds.
- [ ] Play through until the pet is rehomed and adjust rates.

## M7: Cat
- [ ] Choose dog or cat for a new pet.
- [ ] The cat is added through data and sprites, with no new rule code.

## M8: Installers
- [ ] CI builds a `.dmg`, a Windows installer and a Linux AppImage or `.deb` on tagged releases (`cargo-packager` is a candidate; check it first).
- [ ] README notes that unsigned builds trigger OS security warnings.

## Future enhancements
- Spamming Train: consider a cooldown or stronger consequence.
