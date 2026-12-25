# Pocket Pet: Handoff (25 Dec 2026)

## Next goal
M0: see the first rendered sprite, an idle dog.

## Project
- Retro virtual pet in Rust + macroquad 0.4.16, desktop (macOS, Windows, Linux).
- All code and art by local models. Muse Glimmer 1.5 (64k variant) is the main coder; Qwen4-35B-A3B is the second opinion. M0 decides which draws better.
- Local folder: ~/vibecode/pocket-pet. Code goes to my GitHub; the model never pushes.
- "Pocket Pet" is a placeholder name. No licence yet.
- docs/SPEC.md and docs/MILESTONES.md in the repo are the source of truth.

## Status
- Rust installed. Repo setup done; fmt, clippy and tests passed on the Mac.
- To confirm: pushed to GitHub, and CI green on all three systems.
- To confirm: these four doc-only changes were run and committed (check `git log --oneline`):
  - [ ] "Clarify spec": answers to Muse's setup questions.
  - [ ] "Pets are rehomed, never die": at health 0 the pet leaves for a new forever home. No death in text, art or code.
  - [ ] "Add pet sitter": freezes needs for up to 14 days; not for sick or rehomed pets; key S.
  - [ ] "Add training": new M5. Answer a pet's call with Train (key T) to earn points; "sit" at 3. Wrong timing costs a little happiness; never makes the pet leave.

## Milestones
M0 art spike, M1 window, M2 pet logic (includes sitter rules), M3 save and catch-up, M4 playable (includes sitter button and art), M5 training, M6 farewell card and tuning, M7 cat, M8 installers.

## M0 prompt for the model
```text
Read AGENTS.md, docs/SPEC.md and docs/MILESTONES.md. Implement milestone M0 only.
Give me a short plan first and wait for my OK.
```
Art: 24 x 24 text sprites, at most 8 colours, 2 frames, rendered to PNG at 10x.
Allow each model three rounds of fixes and keep the better dog.
If neither is convincing, try 16 x 16 or a simpler creature.

## For the new chat
Attach this file. For art feedback, also attach the rendered PNG and the .sprite file.
