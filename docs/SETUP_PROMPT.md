# Setup prompt

## Before you run it

```sh
mkdir -p ~/vibecode/pocket-pet/docs
cp SPEC.md MILESTONES.md ~/vibecode/pocket-pet/docs/
cd ~/vibecode/pocket-pet
```

## Paste this to the model

```text
You are setting up a new Rust project in the current folder.
First read docs/SPEC.md and docs/MILESTONES.md in full.

Your task is repository setup ONLY. Do not start M0.

1. Run `git init` with `main` as the branch.
2. Create a Cargo workspace with crates pet-core (library), pet-art
   (library plus a `render` binary) and pet-app (binary), under crates/.
   Each gets a minimal placeholder that compiles. pet-core has one smoke test.
3. Pin macroquad to "=0.4.16" in pet-app only. Add other dependencies only
   when a milestone needs them. Commit Cargo.lock.
4. Add .gitignore (target/, .DS_Store), rust-toolchain.toml (stable, with
   rustfmt and clippy) and a short README.md (what it is, how to run and test).
5. Add AGENTS.md with these rules: follow docs/SPEC.md; work on one milestone
   at a time; pet-core has no graphics and never reads the clock; do not
   invent APIs, check the installed crate source in ~/.cargo/registry;
   do not weaken or delete tests to make them pass; ask before adding a
   dependency or changing the spec; never run git push.
6. Add .github/workflows/ci.yml that runs on push and pull request, on
   ubuntu-latest, macos-latest and windows-latest: cargo fmt --check,
   cargo clippy --all-targets -- -D warnings, cargo test.
   On Ubuntu first install: libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev
7. Run fmt, clippy and test locally and fix any failures.
8. Commit with the message "Project setup".

Then stop and report: the files you created, the command output from step 7,
and anything in the spec that is unclear or contradictory.
Do not add a licence and do not push.
```

## Push to GitHub

Create an **empty** repository on GitHub (no README or licence), then:

```sh
git remote add origin git@github.com:<your-username>/pocket-pet.git
git push -u origin main
```

Use the HTTPS URL if you have no SSH key set up. Then check the Actions tab: all three systems should pass.

## For each milestone after that

```text
Read AGENTS.md, docs/SPEC.md and docs/MILESTONES.md. Implement milestone M<n> only.
Give me a short plan first and wait for my OK.
```
