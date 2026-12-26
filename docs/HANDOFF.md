# Pocket Pet: Handoff (26 Dec 2026)

## Next goal
Confirm macOS CI is green, then M5 (training).

## Project
- Retro virtual pet in Rust + macroquad 0.4.16, desktop (macOS, Windows, Linux).
- All code and art by local models. Folder: ~/vibecode/pocket-pet. Code goes to GitHub over SSH; the model never pushes.
- "Pocket Pet" is a placeholder name. No licence yet.
- docs/SPEC.md and docs/MILESTONES.md are the source of truth.
- Machine: M5 Pro Mac, 48GB.

## Status
- M0 to M4 done. M4 step 6 commit: 22f3881. M4 boxes are ticked.
- fmt, clippy and tests are clean (reported by Muse).
- Tested by hand: all actions work, quit/reopen catches up.
- CI: green except **macOS, still pending**.
- Save file: ~/Library/Application Support/Pocket-Pet/pocket-pet.json (version 1; stats are 120 units per point).

## Open items
- [ ] macOS CI finishes green.
- [ ] Sprites are placeholders (sick, sitter and eat were redone once). May redo later with Claude or GPT; that changes the local-models rule, so update the spec first.
- [ ] Cmd+Q exit save not checked by hand (the 60 s save limits any loss).

## Milestones
M0 to M4 done, **M5 training (next)**, M6 farewell card and tuning, M7 cat, M8 installers.

## M5 scope (check against SPEC)
- Train action, calls, PRNG and "sit".
- Confused and sit sprites.
- Save format gains training state.

## Things to check in Muse's M5 plan
- The existing version 1 save loads with the same dog: not treated as corrupt, not reset.
- A newer or bad save is still backed up, never overwritten.
- PRNG is testable with a fixed seed; pet-core still reads no clock.
- Training is refused when rehomed, and follows SPEC for asleep, sick and sitter.
- No death wording.

## Working with Muse
- muse-glimmer-1.5:30b-nvfp4, 64k, in opencode. Medium thinking; High only when stuck.
- Save the approved plan to docs/M5-PLAN.md, then a fresh session per step.
- One commit per step after fmt, clippy and tests pass, then stop.

## M5 prompt for Muse (fresh session)
```text
Read AGENTS.md, docs/SPEC.md and docs/MILESTONES.md. M0 to M4 are complete. Plan milestone M5 only.
Split the plan into small steps, one commit each. Include how an existing version 1 save is loaded.
Keep the plan short and wait for my OK.
```

## For the new chat
Attach this file and paste Muse's M5 plan. Describe visuals in words where possible; images use up limits quickly.