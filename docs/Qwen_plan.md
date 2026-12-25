Plan for M0: Art spike
1. Dependencies — add image to pet-art only, as SPEC §2 already specifies ("image for PNG previews (art tool only)"). No other new deps.
2. Parser in pet-art/src/lib.rs (SPEC §6):
- Palette::parse — reads <char> #RRGGBB lines, ignores blanks, errors naming file+line on: invalid char/hex, use of reserved ./- as palette keys, more than 8 colors.
- Sprite::parse — 24×24 frames separated by ---, errors naming file+line on wrong dimensions, unknown characters, missing/extra separators.
- Error type carries filename, line number, and message.
- Unit tests for each bad-input case plus good parses.
3. render binary — cargo run -p pet-art --bin render -- <file>:
- Loads the sprite and finds assets/palette.txt (searching up from the file's directory, so it works from anywhere).
- Writes a PNG scaled 10× (240×240 for 24×24), frames side by side, nearest-neighbour, transparent background → next to the sprite as assets/dog/idle.png.
4. Art — create assets/palette.txt and assets/dog/idle.sprite (a 2-frame idle dog in a small retro palette), then render it and show you the PNG so you judge whether it looks like a dog.
5. Verification — cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test all clean; then commit.
Two small things you may want to weigh in on (defaults chosen):
- PNG output path: alongside the sprite (assets/dog/idle.png).
- Palette lookup: search upward for assets/palette.txt rather than a fixed flag.