# Pocket Pet: Specification (v1)

Working title. A retro virtual pet for desktop, written in Rust, with all code and art made by local models.

## 1. Scope

**In v1:** one dog, real-time needs, rehoming and welcoming a new pet, saving, four care actions, training, pet sitter mode, installers for macOS, Windows and Linux.

**Not in v1:** sound, notifications, background process, networking, ageing or evolution, multiple pets at once. The second species (cat) comes in M7.

## 2. Tech

- Rust stable, Cargo workspace, `Cargo.lock` committed.
- `macroquad = "=0.4.16"` for window, input and drawing. No Bevy.
- `serde` + `serde_json` for saves, `directories` for the data folder, `chrono` for local time (app only), `image` for PNG previews (art tool only).
- `pet-core` uses `serde` and `serde_json` for the save format and does no file I/O. `pet-app` uses `directories` and `chrono`, and does all file I/O for saves.

| Crate | Contains | May depend on macroquad |
|---|---|---|
| `pet-core` | state, rules, time, save format | No |
| `pet-art` | sprite parsing, `render` binary (text to PNG) | No |
| `pet-app` | window, drawing, input, file locations | Yes |

`pet-core` never reads the system clock. The caller passes in `now` (Unix seconds) and the UTC offset.

## 3. Pet rules

Stats run from 0 to 100 and start at 100. The pet is asleep from 22:00 inclusive to 08:00 exclusive local time. Each 1-minute step is judged by its start time: a step starting before 22:00 or at/after 08:00 is awake, and a step starting at/after 22:00 or before 08:00 is asleep.

| Change per hour | Awake | Asleep |
|---|---|---|
| Fullness | -8 | -2 |
| Happiness | -5 | 0 |
| Cleanliness | -4 | 0 |

**Health** changes per hour, at any hour:

- -1.5 while fullness is 0.
- A further -0.5 while cleanliness is 0.
- +2 while fullness and cleanliness are both above 30.

**States:** hungry (fullness < 30), dirty (cleanliness < 30), sad (happiness < 30), sick (health < 50), rehomed (health 0, permanent: the pet has left to find a new forever home). Happiness does not affect health in v1.

| Action | Effect | Refused when |
|---|---|---|
| Feed | fullness +30 | asleep, or fullness > 90 |
| Play | happiness +20, fullness -5 | asleep or sick |
| Clean | cleanliness = 100 | when rehomed (otherwise never) |
| Medicine | health +30 | not sick |
| Train | during a call: +1 training point and the call ends; otherwise: happiness -5, confused animation and a one-line hint | asleep, rehomed, or with the sitter |

All actions are refused when the pet is rehomed, including Clean. Rehoming is permanent for that pet. The game never shows or mentions death in text, art or code names: health 0 is always described as rehoming. All stats are clamped to 0 to 100. Every rate and threshold lives in one species definition, not scattered through the code: a Rust struct in `pet-core` holding the species' id, rates and thresholds, with one constant per species. The id names its sprite folder (`assets/<id>/`). Adding the cat means a new constant and sprites, with no new rule code.

**Pet sitter:** a "Pet sitter" button (key S) starts sitter mode after a confirmation; the confirmation must be confirmed before anything changes, and cancelling leaves the pet unchanged. While sitter mode is active, all stats are frozen — no decay, no health change and no rehoming — and all four care actions (Feed, Play, Clean and Medicine) are refused. The screen shows the pet with its sitter. Sitter mode cannot start when the pet is sick or rehomed, or when sitter mode is already active. "I'm home" (key S, replacing the "Pet sitter" button while sitter mode is active) ends it immediately, with no confirmation, and normal simulation resumes from that moment from the frozen stats. Sitter mode also ends by itself exactly 14 days after it started, whether or not the player is present, and normal simulation resumes from that moment. The 14 days are a fixed rule, not a species rate.

**Training:** the pet may "call" for attention only when it is awake, not sick, not rehomed and not with the sitter, and fullness, happiness and cleanliness are all above 50. The conditions are checked when a call is due to start; a call that is due while any condition fails is missed, with no penalty, and the next call is scheduled instead. At most 3 calls start per local day, and when the daily limit is reached the next call is scheduled no earlier than the next local midnight. A call lasts 15 minutes; if it is not answered by Train before it expires, it ends with no penalty. Call times come from a seeded random generator whose state is stored in the save, and the next call time is drawn from that generator by the same simulation step used for live play and catch-up, so the two give the same result. The generator is a small deterministic PRNG in `pet-core`; no new dependency is added for it.

The awake window (08:00–22:00 local) is split into three 280-minute thirds (08:00–12:40, 12:40–17:20, 17:20–22:00), with exactly one scheduled attempt at a seeded random minute in each third. A missed attempt is not retried in the same third and is not made up in a later third; the later third gets only its own one attempt. An active call also ends immediately, with no penalty, when the sitter starts, when the pet falls asleep, when the pet becomes sick, or when the pet is rehomed. Starting the sitter clears the next scheduled call; the next call is drawn when sitter mode ends (by "I'm home" or by its 14-day expiry), for the current third unless that third already had an attempt, in which case for the next third. A call is never scheduled when 3 calls have already started on the current local day, including after a timezone (UTC offset) change: the daily count resets only when local time moves forward into a new local day, never when it moves backward.

The "Train" button (key T) is refused when the pet is asleep, rehomed or with the sitter. During a call it gives +1 training point and ends the call. Otherwise — including when the pet is sick — it gives happiness -5, shows the confused animation and shows a one-line hint that the pet is not calling. Training never affects health and never makes the pet leave: no training outcome changes health or rehoming. At 3 training points the pet learns "sit", which it performs now and then when idle. More tricks come later.

**Reference case:** a new pet at 08:00 with no care is hungry at about 9 h, sick between 40 h and 46 h, and rehomed between 65 h and 72 h.

## 4. Time and saving

- Simulate in whole 1-minute steps. The save stores `last_simulated`, advanced only in whole minutes, so no separate remainder field is needed.
- Catch-up after a closed app uses the same function as live play.
- The save stores when the sitter started (Unix seconds, as passed in by the caller), or that no sitter is active. Starting or ending sitter mode is saved like any other action.
- The save stores the training state: training points, any active call (with its expiry time), the next scheduled call time, how many calls have started on the current local day (with the local day that count belongs to), the last third that had a call attempt, and the state of the seeded random generator used for call times. Catch-up uses the same simulation step as live play, so stored call times and generator state advance identically in both.
- While a sitter is active, catch-up advances `last_simulated` through the frozen period without changing any stat. If the 14-day expiry falls inside the catch-up period, the steps before the expiry stay frozen and normal simulation resumes from the expiry moment, not from when the app reopened and not for the whole elapsed period.
- If `now` is earlier than the saved `last_simulated`, apply no change and set `last_simulated` to `now`.
- Save after every action, every 60 seconds and on exit.
- Save file: JSON with a `version` field, in the OS app-data folder. The save version is 2. Write to a temporary file, then rename. A version 1 save still loads as the same pet: its existing fields are unchanged, training points start at 0, there is no active or scheduled call, and the seeded random generator is seeded deterministically from the saved data. Only version 1 and version 2 are known.
- A corrupt save, or a save with an unknown `version` (anything other than 1 or 2), is handled the same way: it is renamed to `.bak`, and the player is told by an on-screen message dismissed with a click. It is never silently overwritten.

## 5. Screen and controls

- Window starts at 640 x 576. Virtual canvas 160 x 144, scaled by whole numbers with nearest-neighbour filtering, letterboxed and centred. The scale is never below 1, and a smaller window crops the canvas instead of scaling it down.
- Top: fullness, happiness, cleanliness and health bars. Middle: the pet. Bottom: four action buttons, a "Train" button, plus a "Pet sitter" button that becomes "I'm home" while sitter mode is active.
- Mouse, or keys F (feed), P (play), C (clean), M (medicine), T (train), and S (pet sitter / I'm home). S starts sitter mode only after the confirmation is accepted, and ends it while sitter mode is active.
- While a call is active, the pet is clearly visible as calling on screen: it plays the calling animation with a visible prompt indicating it is calling for training, so an active call cannot be missed by accident.
- While sitter mode is active the bars show the frozen stats, the pet is shown with its sitter, and the four care actions are refused.
- Farewell card shows the pet happy in its new home, how long it stayed with you, and a "Welcome a new pet" button.

## 6. Art

- Sprites are 24 x 24 text files in `assets/<species>/<animation>.sprite`.
- One character per pixel, `.` is transparent, frames are separated by a line containing `---`.
- `assets/palette.txt` maps each character to a hex colour, one `<char> #RRGGBB` per line, blank lines ignored. `.` and `-` are reserved (`.` is transparent). At most 8 colours; the limit excludes transparency (`.` does not count).
- Animations: idle, eat, sleep, sick, rehomed (happy), sitter (the pet with its sitter), calling, confused, sit. Two frames each.
- Animation priority, highest first: rehomed, sitter, asleep, calling, eating, sick, confused, sit, idle. Hungry, dirty and sad have no animation of their own; they are shown only on the stat bars. "sit" is shown only once the pet has learned it (3 training points) and only when idle; "confused" is shown briefly after Train is used when the pet is not calling.
- Wrong dimensions or unknown characters are errors that name the file and line.
