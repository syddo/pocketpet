# Pocket Pet: Handoff (25 Dec 2026)

## Next goal
Close M1, then start M2 (pet logic, including the sitter rules).

## Project
- Retro virtual pet in Rust + macroquad 0.4.16, desktop (macOS, Windows, Linux).
- All code and art by local models. Folder: ~/vibecode/pocket-pet. Code goes to my GitHub over SSH; the model never pushes.
- "Pocket Pet" is a placeholder name. No licence yet.
- docs/SPEC.md and docs/MILESTONES.md in the repo are the source of truth.
- Machine: M5 Pro Mac, 48GB.

## Models and tools
- Main coder: Muse (muse-glimmer-1.5:30b-nvfp4, 64k) in opencode.
- Qwen4-35B-A3B could not finish M0 at 64k: it compacted, then hit the output token limit.
- Claude Code with local Muse kept compacting at 64k, so I went back to opencode.

## Status
- M0 done: I kept Muse's dog. Merged to main and pushed.
- M1: window, idle animation and ground strip built by Muse. It looks okay to me.
  - Background #A9BCC2, ground #6E5A3E.
  - The dog floated one pixel above the ground; it looks fine now.

## To confirm before M2
- [ ] `git status` is clean and M1 is pushed.
- [ ] CI is green on macOS, Windows and Linux.
- [ ] Tail wags and the dog stays sharp when the window is resized.
- [ ] M1 boxes in docs/MILESTONES.md are ticked, if the model is meant to tick them.
- [ ] `git log --oneline` shows the spec changes: setup answers, rehoming (pets never die), pet sitter, training.

## Milestones
M0 art spike (done), M1 window (closing), M2 pet logic, M3 save and catch-up, M4 playable (sitter button and art), M5 training, M6 farewell card and tuning, M7 cat, M8 installers.

## Rules that matter for M2
- Pets never die: at health 0 the pet leaves for a new forever home. No death in text, art or code.
- Pet sitter: freezes needs for up to 14 days; not for sick or rehomed pets.

## M2 prompt for Muse (fresh session)
```text
Read AGENTS.md, docs/SPEC.md and docs/MILESTONES.md. M0 and M1 are complete. Implement milestone M2 only.
Give me a short plan first and wait for my OK.
```

## For the new chat
Attach this file and paste Muse's M2 plan. For visual feedback, attach a screenshot.
