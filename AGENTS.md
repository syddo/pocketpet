# Agent rules

- Follow `docs/SPEC.md`.
- Work on one milestone at a time (see `docs/MILESTONES.md`).
- `pet-core` has no graphics and never reads the clock.
- Do not invent APIs; check the installed crate source in `~/.cargo/registry`.
- Do not weaken or delete tests to make them pass.
- Ask before adding a dependency or changing the spec.
- Pets are rehomed, never die: at health 0 the pet's state becomes `rehomed`, permanently, and every action is refused. Never show or mention death in game text, art, or code names; use rehoming / farewell-card wording instead.
- Never run `git push`.
