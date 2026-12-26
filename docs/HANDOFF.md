# Pocket Pet: Handoff (26 Dec 2026)

## Next goal
Close the last M5 check, then M6 (farewell card and tuning).

## Project
- Retro virtual pet in Rust + macroquad 0.4.16, desktop (macOS, Windows, Linux).
- All code and art by local models. Folder: ~/vibecode/pocket-pet. GitHub over SSH; the model never pushes.
- "Pocket Pet" is a placeholder name. No licence yet.
- docs/SPEC.md and docs/MILESTONES.md are the source of truth.
- Machine: M5 Pro Mac, 48GB.

## Status
M5 steps 1 to 5 are committed and ticked (5 of 6 boxes).

| Commit | Content |
|---|---|
| 0e70efd | PRNG and call scheduling |
| b7ab969 | Save version 2, version 1 migration |
| 11699ef | Pet::train |
| e07d634 | Calling, confused and sit sprites |
| bf0b6e9 | Train button, T key, priority, prompts |
| b3845b0 | Docs: M5 boxes, future note, handoff |

- fmt, clippy and tests passed at step 5 (reported by Muse).
- Hand testing looked good so far.
- Save: ~/Library/Application Support/Pocket-Pet/pocket-pet.json (version 2; stats are 120 units per point).

## Open items
- [ ] M5 last box: a calling pet is clearly visible, and quit/reopen keeps points and call schedule. Tick it once seen.
- [ ] Push, and confirm CI is green on all three platforms (macOS was pending before M5).
- [ ] Sit animation not confirmed by hand unless 3 training points were reached.
- [ ] Cmd+Q exit save not checked by hand (the 60 s save limits any loss).
- [ ] Sprites are placeholders. Redoing them with Claude or GPT changes the local-models rule, so update the spec first.

## Later (future enhancements)
- Spamming Train: consider a cooldown or stronger consequence.

## Milestones
M0 to M4 done, M5 one check left, **M6 farewell card and tuning (next)**, M7 cat, M8 installers.

## Things to check in Muse's M6 plan
- Scope matches SPEC and MILESTONES; nothing extra.
- Existing version 2 saves load as the same dog, and version 1 still loads.
- Any new saved field means a new save version; old formats stay unchanged.
- A newer or bad save is backed up, never overwritten.
- Tuning changes list old value, new value and the SPEC section affected.
- pet-core reads no clock; tests use fixed seeds and never touch the real save.
- Rehoming and farewell wording only, no death wording.

## Working with Muse
- muse-glimmer-1.5:30b-nvfp4, 64k, in opencode. Medium thinking; High only when stuck.
- Save the approved plan to docs/M6-PLAN.md, then a fresh session per step.
- One commit per step after fmt, clippy and tests pass, then stop.
- It may compact mid-step. Let it finish, then check the diff and report.
- Back up the save before running a build that changes the save format.

## M6 prompt for Muse (fresh session)
```text
Read AGENTS.md, docs/SPEC.md and docs/MILESTONES.md. M0 to M5 code is complete. Plan milestone M6 only; implement nothing.
Split it into small steps, one commit each. State any save format or SPEC changes and how existing saves load.
Keep the plan short, save it to docs/M6-PLAN.md and wait for my OK.
```

## For the new chat
Attach this file and Muse's M6 plan. Describe visuals in words where possible.