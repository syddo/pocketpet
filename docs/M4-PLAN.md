M4 plan — Playable
Scope: pet-app UI + new dog sprites only. Core actions, sitter rules, and save/catch-up already exist (M2/M3). No new dependencies, no spec changes, no pet-core changes unless a bug is found.
Excluded from M4 (later milestones): Train button/calls/confused/sit sprites (M5), farewell card / welcome new pet (M6) — a rehomed pet just shows the happy rehomed animation, with all actions refused by core.
Steps (one commit each, after cargo fmt --check, clippy -D warnings, cargo test pass)
1. Art: new sprites — eat, sleep, sick, rehomed (happy), and sitter (pet with its sitter) in assets/dog/, 2 frames each, 24×24, existing palette only. Verify each parses via the pet-art render binary.
2. Pure UI helpers + tests — stat→bar-width conversion, animation selection (priority: rehomed > sitter > asleep > eating > sick > idle), and button rectangles/hit-testing, as testable functions in pet-app. No behaviour change yet.
3. Stat bars + four care buttons — draw the four bars at the top, Feed/Play/Clean/Medicine buttons at the bottom (mouse + F/P/C/M), call the existing core actions, save after every action, show one-line refusal feedback, and play the eat animation briefly after a successful Feed.
4. State animations — load all sprites, draw sleep when asleep, sick when sick, rehomed when rehomed, sitter while the sitter is active (frozen bars already come from core).
5. Sitter button / “I'm home” — button + key S. Starting opens a confirmation; only confirming starts it, cancelling/Esc leaves the pet untouched. While active the button becomes “I'm home” and ends it immediately with no confirmation. Save after start/end.
6. Quit/reopen check + finish — verify manually that quitting and reopening catches the pet up correctly (existing storage tests already cover this at the logic level), tick the M4 boxes in docs/MILESTONES.md, run the full gates, commit.

command cat >> docs/M4-PLAN.md << 'EOF'

## Approved changes
- After step 1, stop so I can look at the sprites.
- While the confirmation or a save-file message is open, other buttons and keys do nothing.
- Clicks must hit the right buttons after the window is resized.
- The quit/reopen check in step 6 is mine. Ask me for the result before ticking it.
