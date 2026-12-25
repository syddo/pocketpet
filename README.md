# Pocket Pet

A retro virtual pet for desktop, written in Rust. See `docs/SPEC.md` for the
design and `docs/MILESTONES.md` for the plan.

If health reaches 0, the pet is rehomed to a new forever home and a farewell
card welcomes a new pet.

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
