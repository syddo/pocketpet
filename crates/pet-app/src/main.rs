mod storage;
mod ui;

use macroquad::prelude::*;
use pet_art::{Palette, Sprite};
use storage::{app_data_dir, load, now_unix_and_offset, save};

/// Virtual canvas size, in pixels (SPEC section 5). The window shows this
/// canvas scaled by a whole number, letterboxed and centred.
const CANVAS_WIDTH: f32 = 160.0;
const CANVAS_HEIGHT: f32 = 144.0;

/// How long each idle frame stays on screen, in seconds.
const FRAME_DURATION: f64 = 0.5;

/// Background filling the virtual canvas only; the area outside the canvas
/// stays black. SPEC defines no background colour. Kept cool and mid-tone
/// so the dog's dark outline and cream belly stripe stand out.
const CANVAS_BACKGROUND: Color = Color::new(0.66, 0.74, 0.76, 1.0);

/// The dog is drawn at virtual y 60. Its lowest non-transparent sprite row
/// (0-based 22) therefore occupies virtual y 82..83, so the ground strip
/// starts at y 83, directly under the paws, and runs to y 88.
const DOG_Y: f32 = 60.0;
const GROUND_COLOR: Color = Color::new(0.43, 0.35, 0.24, 1.0);
const GROUND_Y: f32 = 83.0;
const GROUND_HEIGHT: f32 = 5.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "Pocket Pet".to_owned(),
        window_width: 640,
        window_height: 576,
        fullscreen: false,
        ..Default::default()
    }
}

/// Where the virtual canvas sits in the window, and by how much it is scaled.
///
/// The scale is the largest whole number that fits, but never below 1: a
/// window smaller than the canvas crops it instead of scaling it down. The
/// origin is floored to a whole pixel so the canvas never lands on a
/// fractional pixel and the dog stays sharp.
#[derive(Debug, PartialEq)]
struct CanvasLayout {
    scale: i32,
    origin_x: f32,
    origin_y: f32,
}

fn canvas_layout(screen_width: f32, screen_height: f32) -> CanvasLayout {
    let scale = ((screen_width / CANVAS_WIDTH)
        .floor()
        .min((screen_height / CANVAS_HEIGHT).floor())
        .max(1.0)) as i32;
    CanvasLayout {
        scale,
        origin_x: ((screen_width - CANVAS_WIDTH * scale as f32) / 2.0).floor(),
        origin_y: ((screen_height - CANVAS_HEIGHT * scale as f32) / 2.0).floor(),
    }
}

/// Turn one parsed sprite frame into a nearest-neighbour texture.
fn frame_to_texture(frame: &pet_art::Frame, palette: &Palette) -> Texture2D {
    let mut bytes = Vec::with_capacity(frame.width() * frame.height() * 4);
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            match frame.pixel(x, y) {
                Some(ch) if ch != '.' => {
                    bytes.extend_from_slice(&palette.get(ch).unwrap_or([0, 0, 0, 0]))
                }
                _ => bytes.extend_from_slice(&[0, 0, 0, 0]),
            }
        }
    }
    let texture = Texture2D::from_rgba8(frame.width() as u16, frame.height() as u16, &bytes);
    texture.set_filter(FilterMode::Nearest);
    texture
}

/// Seconds between periodic saves (SPEC section 4).
const SAVE_INTERVAL_SECS: f64 = 60.0;

/// Debug-only fast-forward rate: 1 real second advances the simulation by
/// 3600 simulated seconds, i.e. 1 hour. Compiled out of release builds.
#[cfg(debug_assertions)]
const DEBUG_FAST_FORWARD_RATE: f64 = 3600.0;
/// Debug-clock rate while fast-forward is off: simulation follows real time.
#[cfg(debug_assertions)]
const DEBUG_NORMAL_RATE: f64 = 1.0;

/// Debug-only virtual clock, used instead of the real clock so fast-forward
/// can run the simulation at `DEBUG_FAST_FORWARD_RATE`.
///
/// It is anchored at a `(real time, virtual time)` pair and advances
/// monotonically: toggling fast-forward re-anchors at the current virtual
/// time, so turning it off continues at 1x from there instead of snapping
/// back to the real clock (which would rewind `last_simulated` and
/// re-simulate minutes that already decayed the stats). `get_time()` is the
/// real-time source; the pair it is fed here is the only clock reading.
#[cfg(debug_assertions)]
#[derive(Debug, PartialEq)]
struct DebugClock {
    /// Virtual (simulated) time at `anchor_real`.
    anchor_virtual: i64,
    /// `get_time()` value at which `anchor_virtual` was sampled.
    anchor_real: f64,
    /// Simulated seconds per real second.
    rate: f64,
}

#[cfg(debug_assertions)]
impl DebugClock {
    fn new(now: i64, real_time: f64) -> Self {
        Self {
            anchor_virtual: now,
            anchor_real: real_time,
            rate: DEBUG_NORMAL_RATE,
        }
    }

    /// Simulated time at `real_time`, never before `anchor_virtual`.
    fn now(&self, real_time: f64) -> i64 {
        let elapsed = (real_time - self.anchor_real).max(0.0);
        self.anchor_virtual + (elapsed * self.rate) as i64
    }

    fn is_fast_forward(&self) -> bool {
        self.rate == DEBUG_FAST_FORWARD_RATE
    }

    /// Switch between 1x and fast-forward, re-anchoring at the virtual
    /// time reached so far so the clock never moves backwards.
    fn toggle(&mut self, real_time: f64) {
        self.anchor_virtual = self.now(real_time);
        self.anchor_real = real_time;
        self.rate = if self.is_fast_forward() {
            DEBUG_NORMAL_RATE
        } else {
            DEBUG_FAST_FORWARD_RATE
        };
    }
}

/// How long the eat animation plays after a successful Feed.
const EAT_DURATION_SECS: f64 = 1.5;

/// How long the confused animation plays after a not-calling Train.
const CONFUSED_DURATION_SECS: f64 = 1.5;

/// How often a trained pet sits when otherwise idle, and how long it sits.
const SIT_INTERVAL_SECS: f64 = 10.0;
const SIT_DURATION_SECS: f64 = 2.0;

/// How long a one-line refusal message stays on screen.
const FEEDBACK_DURATION_SECS: f64 = 3.0;

const BAR_TRACK_COLOR: Color = Color::new(0.15, 0.15, 0.15, 1.0);
const BAR_FULLNESS_COLOR: Color = Color::new(0.85, 0.55, 0.15, 1.0);
const BAR_HAPPINESS_COLOR: Color = Color::new(0.85, 0.45, 0.60, 1.0);
const BAR_CLEANLINESS_COLOR: Color = Color::new(0.35, 0.60, 0.85, 1.0);
const BAR_HEALTH_COLOR: Color = Color::new(0.35, 0.75, 0.35, 1.0);
const BUTTON_COLOR: Color = Color::new(0.85, 0.82, 0.70, 1.0);
const BUTTON_BORDER_COLOR: Color = Color::new(0.15, 0.15, 0.15, 1.0);
const TEXT_COLOR: Color = Color::new(0.15, 0.15, 0.15, 1.0);
const FEEDBACK_COLOR: Color = Color::new(0.75, 0.15, 0.10, 1.0);

/// Parse a built-in sprite and turn each frame into a texture.
fn load_sprite_frames(name: &str, contents: &str, palette: &Palette) -> Vec<Texture2D> {
    Sprite::parse(name, contents, palette)
        .unwrap_or_else(|err| panic!("built-in sprite {name} should parse: {err}"))
        .frames
        .iter()
        .map(|frame| frame_to_texture(frame, palette))
        .collect()
}

fn button_label(button: ui::Button) -> &'static str {
    match button {
        ui::Button::Feed => "Feed",
        ui::Button::Play => "Play",
        ui::Button::Clean => "Clean",
        ui::Button::Medicine => "Medicine",
    }
}

fn stat_value(pet: &pet_core::Pet, bar: ui::StatBar) -> i32 {
    match bar {
        ui::StatBar::Fullness => pet.fullness(),
        ui::StatBar::Happiness => pet.happiness(),
        ui::StatBar::Cleanliness => pet.cleanliness(),
        ui::StatBar::Health => pet.health(),
    }
}

fn bar_label(bar: ui::StatBar) -> &'static str {
    match bar {
        ui::StatBar::Fullness => "Full",
        ui::StatBar::Happiness => "Happy",
        ui::StatBar::Cleanliness => "Clean",
        ui::StatBar::Health => "Health",
    }
}

fn bar_color(bar: ui::StatBar) -> Color {
    match bar {
        ui::StatBar::Fullness => BAR_FULLNESS_COLOR,
        ui::StatBar::Happiness => BAR_HAPPINESS_COLOR,
        ui::StatBar::Cleanliness => BAR_CLEANLINESS_COLOR,
        ui::StatBar::Health => BAR_HEALTH_COLOR,
    }
}

/// Save the pet, unless saving is blocked, and restart the periodic-save
/// clock. Used after every action that changes (or attempts to change) state.
fn persist(
    pet: &mut pet_core::Pet,
    now: i64,
    offset: i32,
    save_blocked: bool,
    last_save_at: &mut f64,
) {
    if !save_blocked {
        if let Some(dir) = app_data_dir() {
            let _ = save(&dir, pet, now, offset);
            *last_save_at = get_time();
        }
    }
}

/// Run one care action through the existing core rules.
fn do_action(
    pet: &mut pet_core::Pet,
    button: ui::Button,
    now: i64,
    utc_offset_seconds: i32,
) -> Result<(), pet_core::Refusal> {
    match button {
        ui::Button::Feed => pet.feed(now, utc_offset_seconds),
        ui::Button::Play => pet.play(now, utc_offset_seconds),
        ui::Button::Clean => pet.clean(now, utc_offset_seconds),
        ui::Button::Medicine => pet.medicine(now, utc_offset_seconds),
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Intercept window close so the exit save runs before quitting.
    prevent_quit();
    let (now, offset) = now_unix_and_offset();
    let outcome = match app_data_dir() {
        Some(dir) => load(&dir, now, offset),
        None => storage::LoadOutcome {
            pet: pet_core::Pet::new(pet_core::DOG, now),
            message: Some(
                "No app-data folder was found, so no save can be loaded or kept.".to_owned(),
            ),
            save_blocked: true,
        },
    };
    let mut pet = outcome.pet;
    let mut message = outcome.message;
    let save_blocked = outcome.save_blocked;
    let mut last_save_at = get_time();
    // Debug only: F1 toggles fast-forward (1 second = 1 hour). Release
    // builds use the real clock below and have no `DebugClock` at all.
    #[cfg(debug_assertions)]
    let mut debug_clock = DebugClock::new(now, get_time());

    let palette = Palette::parse(
        "assets/palette.txt",
        include_str!("../../../assets/palette.txt"),
    )
    .expect("built-in palette should parse");
    let idle_frames = load_sprite_frames(
        "assets/dog/idle.sprite",
        include_str!("../../../assets/dog/idle.sprite"),
        &palette,
    );
    let eat_frames = load_sprite_frames(
        "assets/dog/eat.sprite",
        include_str!("../../../assets/dog/eat.sprite"),
        &palette,
    );
    let sleep_frames = load_sprite_frames(
        "assets/dog/sleep.sprite",
        include_str!("../../../assets/dog/sleep.sprite"),
        &palette,
    );
    let sick_frames = load_sprite_frames(
        "assets/dog/sick.sprite",
        include_str!("../../../assets/dog/sick.sprite"),
        &palette,
    );
    let rehomed_frames = load_sprite_frames(
        "assets/dog/rehomed.sprite",
        include_str!("../../../assets/dog/rehomed.sprite"),
        &palette,
    );
    let sitter_frames = load_sprite_frames(
        "assets/dog/sitter.sprite",
        include_str!("../../../assets/dog/sitter.sprite"),
        &palette,
    );
    let calling_frames = load_sprite_frames(
        "assets/dog/calling.sprite",
        include_str!("../../../assets/dog/calling.sprite"),
        &palette,
    );
    let confused_frames = load_sprite_frames(
        "assets/dog/confused.sprite",
        include_str!("../../../assets/dog/confused.sprite"),
        &palette,
    );
    let sit_frames = load_sprite_frames(
        "assets/dog/sit.sprite",
        include_str!("../../../assets/dog/sit.sprite"),
        &palette,
    );
    // Eat animation runs until this `get_time()`; 0.0 means it is not playing.
    let mut eating_until: f64 = 0.0;
    // Confused animation runs until this `get_time()`; 0.0 means not playing.
    let mut confused_until: f64 = 0.0;
    // Next `get_time()` at which the sit window opens (UI timer only).
    let mut next_sit_at: f64 = get_time() + SIT_INTERVAL_SECS;
    // One-line refusal feedback and when it expires; None means none showing.
    let mut feedback: Option<(String, f64)> = None;
    // Whether the "start pet sitter?" confirmation is open. While open, the
    // pet is untouched and only confirm/cancel inputs do anything.
    let mut confirm_sitter = false;

    loop {
        // Debug builds drive the pet from the virtual debug clock (F1
        // toggles fast-forward); release builds use the real clock.
        let (now, offset) = {
            #[cfg(debug_assertions)]
            {
                if is_key_pressed(KeyCode::F1) {
                    debug_clock.toggle(get_time());
                }
                (debug_clock.now(get_time()), now_unix_and_offset().1)
            }
            #[cfg(not(debug_assertions))]
            {
                now_unix_and_offset()
            }
        };
        pet.advance_to(now, offset);
        let layout = canvas_layout(screen_width(), screen_height());
        let scale = layout.scale as f32;
        if let Some(dir) = app_data_dir() {
            if !save_blocked
                && (is_quit_requested() || get_time() - last_save_at >= SAVE_INTERVAL_SECS)
            {
                // `save` advances again before writing, so the file
                // always holds the pet caught up to `now`.
                let _ = save(&dir, &mut pet, now, offset);
                last_save_at = get_time();
            }
        }
        if message.is_some() {
            // While a save-file message is open, other buttons and keys do
            // nothing; a click only dismisses it.
            if is_mouse_button_pressed(MouseButton::Left) {
                message = None;
            }
        } else if confirm_sitter {
            // While the confirmation is open, other buttons and keys do
            // nothing; only confirming (Enter/Y or the Confirm button)
            // starts the sitter, and cancelling (Esc/N or Cancel) leaves
            // the pet untouched.
            let mut decision = None;
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Y) {
                decision = Some(ui::SitterConfirmationButton::Confirm);
            } else if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::N) {
                decision = Some(ui::SitterConfirmationButton::Cancel);
            } else if is_mouse_button_pressed(MouseButton::Left) {
                let (mouse_x, mouse_y) = mouse_position();
                decision = ui::confirmation_button_at_screen(
                    scale,
                    layout.origin_x,
                    layout.origin_y,
                    mouse_x,
                    mouse_y,
                );
            }
            match decision {
                Some(ui::SitterConfirmationButton::Confirm) => {
                    confirm_sitter = false;
                    if let Err(refusal) = pet.start_sitter(now, offset) {
                        feedback = Some((
                            format!("Refused: {refusal}"),
                            get_time() + FEEDBACK_DURATION_SECS,
                        ));
                    }
                    persist(&mut pet, now, offset, save_blocked, &mut last_save_at);
                }
                Some(ui::SitterConfirmationButton::Cancel) => {
                    confirm_sitter = false;
                }
                None => {}
            }
        } else {
            // Sitter request: while active, end immediately with no
            // confirmation; otherwise only open the confirmation.
            let mut sitter_requested = false;
            let mut train_requested = false;
            let mut pressed = None;
            if is_key_pressed(KeyCode::S) {
                sitter_requested = true;
            } else if is_key_pressed(KeyCode::T) {
                train_requested = true;
            } else if is_key_pressed(KeyCode::F) {
                pressed = Some(ui::Button::Feed);
            } else if is_key_pressed(KeyCode::P) {
                pressed = Some(ui::Button::Play);
            } else if is_key_pressed(KeyCode::C) {
                pressed = Some(ui::Button::Clean);
            } else if is_key_pressed(KeyCode::M) {
                pressed = Some(ui::Button::Medicine);
            } else if is_mouse_button_pressed(MouseButton::Left) {
                let (mouse_x, mouse_y) = mouse_position();
                if ui::sitter_button_at_screen(
                    scale,
                    layout.origin_x,
                    layout.origin_y,
                    mouse_x,
                    mouse_y,
                ) {
                    sitter_requested = true;
                } else if ui::train_button_at_screen(
                    scale,
                    layout.origin_x,
                    layout.origin_y,
                    mouse_x,
                    mouse_y,
                ) {
                    train_requested = true;
                } else {
                    pressed = ui::button_at_screen(
                        scale,
                        layout.origin_x,
                        layout.origin_y,
                        mouse_x,
                        mouse_y,
                    );
                }
            }
            if sitter_requested {
                if pet.is_sitter_active() {
                    if let Err(refusal) = pet.end_sitter(now, offset) {
                        feedback = Some((
                            format!("Refused: {refusal}"),
                            get_time() + FEEDBACK_DURATION_SECS,
                        ));
                    }
                    persist(&mut pet, now, offset, save_blocked, &mut last_save_at);
                } else {
                    confirm_sitter = true;
                }
            } else if train_requested {
                match pet.train(now, offset) {
                    Ok(pet_core::TrainOutcome::AnsweredCall) => {}
                    Ok(pet_core::TrainOutcome::NotCalling) => {
                        confused_until = get_time() + CONFUSED_DURATION_SECS;
                        feedback = Some((
                            ui::NOT_CALLING_HINT.to_owned(),
                            get_time() + FEEDBACK_DURATION_SECS,
                        ));
                    }
                    Err(refusal) => {
                        feedback = Some((
                            format!("Refused: {refusal}"),
                            get_time() + FEEDBACK_DURATION_SECS,
                        ));
                    }
                }
                persist(&mut pet, now, offset, save_blocked, &mut last_save_at);
            } else if let Some(button) = pressed {
                match do_action(&mut pet, button, now, offset) {
                    Ok(()) => {
                        if button == ui::Button::Feed {
                            eating_until = get_time() + EAT_DURATION_SECS;
                        }
                    }
                    Err(refusal) => {
                        feedback = Some((
                            format!("Refused: {refusal}"),
                            get_time() + FEEDBACK_DURATION_SECS,
                        ));
                    }
                }
                // Save after every action, successful or refused.
                persist(&mut pet, now, offset, save_blocked, &mut last_save_at);
            }
        }
        if is_quit_requested() {
            break;
        }
        clear_background(BLACK);
        draw_rectangle(
            layout.origin_x,
            layout.origin_y,
            CANVAS_WIDTH * scale,
            CANVAS_HEIGHT * scale,
            CANVAS_BACKGROUND,
        );
        draw_rectangle(
            layout.origin_x,
            layout.origin_y + GROUND_Y * scale,
            CANVAS_WIDTH * scale,
            GROUND_HEIGHT * scale,
            GROUND_COLOR,
        );

        // Stat bars at the top, in virtual-canvas coordinates.
        for bar in ui::StatBar::all() {
            let rect = bar.rect();
            let x = layout.origin_x + rect.x * scale;
            let y = layout.origin_y + rect.y * scale;
            draw_text(
                bar_label(bar),
                layout.origin_x + 2.0 * scale,
                y + rect.height * scale,
                8.0 * scale,
                TEXT_COLOR,
            );
            draw_rectangle(
                x,
                y,
                rect.width * scale,
                rect.height * scale,
                BAR_TRACK_COLOR,
            );
            let filled = ui::bar_width(stat_value(&pet, bar), rect.width);
            if filled > 0.0 {
                draw_rectangle(x, y, filled * scale, rect.height * scale, bar_color(bar));
            }
        }

        // Centred in virtual-canvas coordinates: (160 - 24) / 2, (144 - 24) / 2.
        // `select_animation` applies the priority from SPEC section 6
        // (rehomed > sitter > asleep > calling > eating > sick > confused
        // > sit > idle). Sit is gated by its UI timer below and by the
        // training-point threshold; higher-priority states still win.
        let now_secs = get_time();
        if now_secs >= next_sit_at + SIT_DURATION_SECS {
            next_sit_at = now_secs + SIT_INTERVAL_SECS;
        }
        let eating = now_secs < eating_until;
        let confused = now_secs < confused_until;
        let sitting = ui::can_sit(pet.training_points())
            && now_secs >= next_sit_at
            && now_secs < next_sit_at + SIT_DURATION_SECS;
        let animation = ui::select_animation(ui::animation_state_for(
            &pet,
            now,
            offset,
            eating,
            pet.is_call_active(),
            confused,
            sitting,
        ));
        let frames = match animation {
            ui::Animation::Idle => &idle_frames,
            ui::Animation::Eat => &eat_frames,
            ui::Animation::Sleep => &sleep_frames,
            ui::Animation::Sick => &sick_frames,
            ui::Animation::Rehomed => &rehomed_frames,
            ui::Animation::Sitter => &sitter_frames,
            ui::Animation::Calling => &calling_frames,
            ui::Animation::Confused => &confused_frames,
            ui::Animation::Sit => &sit_frames,
        };
        let frame = &frames[(get_time() / FRAME_DURATION) as usize % frames.len()];
        draw_texture_ex(
            frame,
            layout.origin_x + 68.0 * scale,
            layout.origin_y + DOG_Y * scale,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(24.0 * scale, 24.0 * scale)),
                ..Default::default()
            },
        );

        // Call prompt above the pet, below the stat bars; otherwise
        // one-line refusal / not-calling feedback.
        if pet.is_call_active() {
            draw_text(
                ui::CALL_PROMPT,
                layout.origin_x + 4.0 * scale,
                layout.origin_y + 54.0 * scale,
                8.0 * scale,
                FEEDBACK_COLOR,
            );
        } else if let Some((text, until)) = &feedback {
            if get_time() >= *until {
                feedback = None;
            } else {
                draw_text(
                    text,
                    layout.origin_x + 4.0 * scale,
                    layout.origin_y + 54.0 * scale,
                    8.0 * scale,
                    FEEDBACK_COLOR,
                );
            }
        }

        // Debug-only fast-forward indicator (absent from release builds).
        #[cfg(debug_assertions)]
        if debug_clock.is_fast_forward() {
            draw_text(
                "FF: 1s = 1h",
                layout.origin_x + 4.0 * scale,
                layout.origin_y + 44.0 * scale,
                8.0 * scale,
                FEEDBACK_COLOR,
            );
        }

        // Care buttons at the bottom.
        for button in ui::Button::all() {
            let rect = button.rect();
            let x = layout.origin_x + rect.x * scale;
            let y = layout.origin_y + rect.y * scale;
            draw_rectangle(x, y, rect.width * scale, rect.height * scale, BUTTON_COLOR);
            draw_rectangle_lines(
                x,
                y,
                rect.width * scale,
                rect.height * scale,
                1.0 * scale,
                BUTTON_BORDER_COLOR,
            );
            draw_text(
                button_label(button),
                x + 8.0 * scale,
                y + (rect.height - 4.0) * scale,
                8.0 * scale,
                TEXT_COLOR,
            );
        }
        // Pet-sitter button, above the care buttons.
        let sitter_rect = ui::sitter_button_rect();
        let x = layout.origin_x + sitter_rect.x * scale;
        let y = layout.origin_y + sitter_rect.y * scale;
        draw_rectangle(
            x,
            y,
            sitter_rect.width * scale,
            sitter_rect.height * scale,
            BUTTON_COLOR,
        );
        draw_rectangle_lines(
            x,
            y,
            sitter_rect.width * scale,
            sitter_rect.height * scale,
            1.0 * scale,
            BUTTON_BORDER_COLOR,
        );
        draw_text(
            ui::sitter_button_label(pet.is_sitter_active()),
            x + 8.0 * scale,
            y + (sitter_rect.height - 4.0) * scale,
            8.0 * scale,
            TEXT_COLOR,
        );
        // Train button, right of the pet-sitter button in the same row.
        let train_rect = ui::train_button_rect();
        let x = layout.origin_x + train_rect.x * scale;
        let y = layout.origin_y + train_rect.y * scale;
        draw_rectangle(
            x,
            y,
            train_rect.width * scale,
            train_rect.height * scale,
            BUTTON_COLOR,
        );
        draw_rectangle_lines(
            x,
            y,
            train_rect.width * scale,
            train_rect.height * scale,
            1.0 * scale,
            BUTTON_BORDER_COLOR,
        );
        draw_text(
            ui::train_button_label(),
            x + 8.0 * scale,
            y + (train_rect.height - 4.0) * scale,
            8.0 * scale,
            TEXT_COLOR,
        );

        if confirm_sitter {
            let panel = ui::confirmation_panel_rect();
            let px = layout.origin_x + panel.x * scale;
            let py = layout.origin_y + panel.y * scale;
            draw_rectangle(
                px,
                py,
                panel.width * scale,
                panel.height * scale,
                Color::new(0.85, 0.82, 0.70, 0.95),
            );
            draw_rectangle_lines(
                px,
                py,
                panel.width * scale,
                panel.height * scale,
                1.0 * scale,
                BUTTON_BORDER_COLOR,
            );
            draw_text(
                "Start a pet sitter?",
                px + 8.0 * scale,
                py + 18.0 * scale,
                8.0 * scale,
                TEXT_COLOR,
            );
            for button in [
                ui::SitterConfirmationButton::Confirm,
                ui::SitterConfirmationButton::Cancel,
            ] {
                let rect = ui::confirmation_button_rect(button);
                let bx = layout.origin_x + rect.x * scale;
                let by = layout.origin_y + rect.y * scale;
                draw_rectangle(
                    bx,
                    by,
                    rect.width * scale,
                    rect.height * scale,
                    BUTTON_COLOR,
                );
                draw_rectangle_lines(
                    bx,
                    by,
                    rect.width * scale,
                    rect.height * scale,
                    1.0 * scale,
                    BUTTON_BORDER_COLOR,
                );
                draw_text(
                    match button {
                        ui::SitterConfirmationButton::Confirm => "Yes",
                        ui::SitterConfirmationButton::Cancel => "No",
                    },
                    bx + 8.0 * scale,
                    by + (rect.height - 4.0) * scale,
                    8.0 * scale,
                    TEXT_COLOR,
                );
            }
        }
        if let Some(text) = &message {
            draw_rectangle(
                0.0,
                0.0,
                screen_width(),
                40.0,
                Color::new(0.1, 0.1, 0.1, 0.85),
            );
            draw_text(text, 10.0, 25.0, 18.0, WHITE);
            draw_text("(click to dismiss)", 10.0, 38.0, 12.0, WHITE);
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_is_exactly_scale_4() {
        assert_eq!(
            canvas_layout(640.0, 576.0),
            CanvasLayout {
                scale: 4,
                origin_x: 0.0,
                origin_y: 0.0,
            }
        );
    }

    #[test]
    fn non_multiple_window_uses_largest_fitting_scale_and_letterboxes() {
        // Height limits the scale (600 / 144 = 4.16), leaving side bars.
        assert_eq!(
            canvas_layout(800.0, 600.0),
            CanvasLayout {
                scale: 4,
                origin_x: 80.0,
                origin_y: 12.0,
            }
        );
    }

    #[test]
    fn fractional_origin_is_floored_to_a_whole_pixel() {
        // (641 - 640) / 2 = 0.5 -> 0, and (577 - 576) / 2 = 0.5 -> 0.
        assert_eq!(
            canvas_layout(641.0, 577.0),
            CanvasLayout {
                scale: 4,
                origin_x: 0.0,
                origin_y: 0.0,
            }
        );
        // (801 - 640) / 2 = 80.5 -> 80.
        assert_eq!(canvas_layout(801.0, 576.0).origin_x, 80.0);
    }

    #[test]
    fn window_smaller_than_canvas_crops_at_scale_1() {
        assert_eq!(
            canvas_layout(100.0, 100.0),
            CanvasLayout {
                scale: 1,
                origin_x: -30.0,
                origin_y: -22.0,
            }
        );
        // A fractional negative origin floors away from zero: -29.5 -> -30.
        assert_eq!(canvas_layout(101.0, 100.0).origin_x, -30.0);
        assert_eq!(canvas_layout(0.0, 0.0).scale, 1);
    }

    #[test]
    fn all_built_in_dog_sprites_parse_with_two_frames() {
        let palette = Palette::parse(
            "assets/palette.txt",
            include_str!("../../../assets/palette.txt"),
        )
        .unwrap();
        let sprites: [(&str, &str); 9] = [
            (
                "assets/dog/idle.sprite",
                include_str!("../../../assets/dog/idle.sprite"),
            ),
            (
                "assets/dog/eat.sprite",
                include_str!("../../../assets/dog/eat.sprite"),
            ),
            (
                "assets/dog/sleep.sprite",
                include_str!("../../../assets/dog/sleep.sprite"),
            ),
            (
                "assets/dog/sick.sprite",
                include_str!("../../../assets/dog/sick.sprite"),
            ),
            (
                "assets/dog/rehomed.sprite",
                include_str!("../../../assets/dog/rehomed.sprite"),
            ),
            (
                "assets/dog/sitter.sprite",
                include_str!("../../../assets/dog/sitter.sprite"),
            ),
            (
                "assets/dog/calling.sprite",
                include_str!("../../../assets/dog/calling.sprite"),
            ),
            (
                "assets/dog/confused.sprite",
                include_str!("../../../assets/dog/confused.sprite"),
            ),
            (
                "assets/dog/sit.sprite",
                include_str!("../../../assets/dog/sit.sprite"),
            ),
        ];
        for (name, contents) in sprites {
            let sprite = Sprite::parse(name, contents, &palette)
                .unwrap_or_else(|err| panic!("{name} should parse: {err}"));
            assert_eq!(sprite.frames.len(), 2, "{name} should have 2 frames");
        }
    }

    #[test]
    fn ground_top_is_directly_under_lowest_non_transparent_sprite_row() {
        let palette = Palette::parse(
            "assets/palette.txt",
            include_str!("../../../assets/palette.txt"),
        )
        .unwrap();
        let sprite = Sprite::parse(
            "assets/dog/idle.sprite",
            include_str!("../../../assets/dog/idle.sprite"),
            &palette,
        )
        .unwrap();
        let lowest_row = sprite
            .frames
            .iter()
            .flat_map(|frame| (0..frame.height()).map(move |y| (frame, y)))
            .filter(|(frame, y)| {
                (0..frame.width()).any(|x| matches!(frame.pixel(x, *y), Some(ch) if ch != '.'))
            })
            .map(|(_, y)| y)
            .max()
            .unwrap();
        // The lowest opaque row sits at virtual y DOG_Y + lowest_row, so its
        // bottom edge is DOG_Y + lowest_row + 1: exactly where the ground starts.
        assert_eq!(GROUND_Y, DOG_Y + lowest_row as f32 + 1.0);
        assert_eq!(GROUND_Y + GROUND_HEIGHT, 88.0);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn debug_clock_starts_at_1x_and_fast_forward_is_one_hour_per_second() {
        assert_eq!(DEBUG_FAST_FORWARD_RATE, 3600.0);
        let mut clock = DebugClock::new(1_000, 10.0);
        assert!(!clock.is_fast_forward());
        assert_eq!(clock.now(10.0), 1_000);
        assert_eq!(clock.now(11.0), 1_001);
        clock.toggle(11.0);
        assert!(clock.is_fast_forward());
        // One real second after toggling, one simulated hour has passed.
        assert_eq!(clock.now(12.0), 1_001 + 3600);
        assert_eq!(clock.now(11.5), 1_001 + 1800);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn debug_clock_toggle_off_continues_at_1x_from_fast_forwarded_time() {
        let mut clock = DebugClock::new(1_000, 10.0);
        clock.toggle(10.0);
        assert_eq!(clock.now(12.0), 1_000 + 2 * 3600);
        clock.toggle(12.0);
        assert!(!clock.is_fast_forward());
        // No snap back to real time: it keeps going from the virtual time
        // reached, at 1x, so `advance_to` never sees a backwards jump.
        assert_eq!(clock.now(13.0), 1_000 + 2 * 3600 + 1);
        assert_eq!(clock.now(12.0), 1_000 + 2 * 3600);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn debug_clock_never_moves_backwards_on_a_stale_real_time() {
        let clock = DebugClock::new(1_000, 10.0);
        assert_eq!(clock.now(9.0), 1_000);
    }
}
