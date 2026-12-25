# Pocket Pet

A retro virtual pet for desktop, written in Rust. See `docs/SPEC.md` for the
design and `docs/MILESTONES.md` for the plan.

## Run

```sh
cargo run -p pet-app
```

## Test

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
