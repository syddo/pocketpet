# Pocket Pet: Specification (v1)

Working title. A retro virtual pet for desktop, written in Rust, with all code and art made by local models.

## 1. Scope

**In v1:** one dog, real-time needs, death and restart, saving, four care actions, installers for macOS, Windows and Linux.

**Not in v1:** sound, notifications, background process, networking, ageing or evolution, multiple pets at once. The second species (cat) comes in M6.

## 2. Tech

- Rust stable, Cargo workspace, `Cargo.lock` committed.
- `macroquad = "=0.4.16"` for window, input and drawing. No Bevy.
- `serde` + `serde_json` for saves, `directories` for the data folder, `chrono` for local time (app only), `image` for PNG previews (art tool only).

| Crate | Contains | May depend on macroquad |
|---|---|---|
| `pet-core` | state, rules, time, save format | No |
| `pet-art` | sprite parsing, `render` binary (text to PNG) | No |
| `pet-app` | window, drawing, input, file locations | Yes |

`pet-core` never reads the system clock. The caller passes in `now` (Unix seconds) and the UTC offset.

## 3. Pet rules

Stats run from 0 to 100 and start at 100. The pet sleeps from 22:00 to 08:00 local time.

| Change per hour | Awake | Asleep |
|---|---|---|
| Fullness | -8 | -2 |
| Happiness | -5 | 0 |
| Cleanliness | -4 | 0 |

**Health** changes at any hour:

- -1.5 while fullness is 0.
- A further -0.5 while cleanliness is 0.
- +2 while fullness and cleanliness are both above 30.

**States:** hungry (fullness < 30), dirty (cleanliness < 30), sad (happiness < 30), sick (health < 50), dead (health 0, permanent). Happiness does not affect health in v1.

| Action | Effect | Refused when |
|---|---|---|
| Feed | fullness +30 | asleep, or fullness > 90 |
| Play | happiness +20, fullness -5 | asleep or sick |
| Clean | cleanliness = 100 | never |
| Medicine | health +30 | not sick |

All actions are refused when the pet is dead. All stats are clamped to 0 to 100. Every rate and threshold lives in one species definition, not scattered through the code.

**Reference case:** a new pet at 08:00 with no care is hungry at about 9 h, sick between 40 h and 46 h, and dead between 65 h and 72 h.

## 4. Time and saving

- Simulate in whole 1-minute steps. Keep the unused seconds for next time.
- Catch-up after a closed app uses the same function as live play.
- If `now` is earlier than the saved time, apply no change and reset the saved time to `now`.
- Save after every action, every 60 seconds and on exit.
- Save file: JSON with a `version` field, in the OS app-data folder. Write to a temporary file, then rename.
- A corrupt save is renamed to `.bak` and the player is told. It is never silently overwritten.

## 5. Screen and controls

- Virtual canvas 160 x 144, scaled by whole numbers with nearest-neighbour filtering, letterboxed.
- Top: fullness, happiness, cleanliness and health bars. Middle: the pet. Bottom: four action buttons.
- Mouse, or keys F (feed), P (play), C (clean), M (medicine).
- Death screen shows how long the pet lived and offers a new pet.

## 6. Art

- Sprites are 24 x 24 text files in `assets/<species>/<animation>.sprite`.
- One character per pixel, `.` is transparent, frames are separated by a line containing `---`.
- `assets/palette.txt` maps each character to a hex colour, at most 8 colours.
- Animations: idle, eat, sleep, sick, dead. Two frames each.
- Wrong dimensions or unknown characters are errors that name the file and line.
