Plan — M0 only: Art spike
Scope: No pet-core / pet-app logic. Only pet-art, assets/, and tests.
1. Palette parser (crates/pet-art)
- Parse assets/palette.txt: <char> #RRGGBB per line, blank lines ignored.
- Reject: malformed lines, invalid hex, ./- as colours, duplicate chars, >8 colours (. excluded).
- Errors name the file and line.
2. Sprite parser
- Parse 24×24 frames separated by a --- line; exactly 2 frames for idle.
- Reject: wrong width/height, unknown characters (not in palette, not .), trailing/empty frames.
- Errors name the file and line. No graphics, no clock — pure parsing/data.
3. Tests for bad input: bad dimensions, unknown char, bad hex, >8 colours, reserved chars, missing separator — plus valid 2-frame parse.
4. Render binary
- cargo run -p pet-art --bin render -- <file> writes a PNG scaled 10× (240×480 for 2 frames, frames stacked vertically or side-by-side — confirm layout in implementation).
- Finds/uses the palette (default assets/palette.txt, or alongside the sprite — decide and document in code).
5. Art: create assets/palette.txt (≤8 colours) and assets/dog/idle.sprite — 2 frames, 24×24, a dog. Render it for your judgement.
6. Verify: cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test, then render the PNG. Stop after M0 for your dog judgement before M1.
Needs your OK first (per AGENTS.md):
- Adding image to pet-art only — SPEC §2 reserves image for PNG previews in the art tool, but pins no version. Installed cache has image-0.24.9. Propose image = "0.24" for pet-art only.