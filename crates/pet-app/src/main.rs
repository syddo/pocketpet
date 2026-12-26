mod storage;
// M4 step 2: pure UI helpers, not yet wired into drawing/input (step 3).
#[allow(dead_code)]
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

    let palette = Palette::parse(
        "assets/palette.txt",
        include_str!("../../../assets/palette.txt"),
    )
    .expect("built-in palette should parse");
    let sprite = Sprite::parse(
        "assets/dog/idle.sprite",
        include_str!("../../../assets/dog/idle.sprite"),
        &palette,
    )
    .expect("built-in idle dog sprite should parse");
    let frames: Vec<Texture2D> = sprite
        .frames
        .iter()
        .map(|frame| frame_to_texture(frame, &palette))
        .collect();

    loop {
        let (now, offset) = now_unix_and_offset();
        pet.advance_to(now, offset);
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
        if message.is_some() && is_mouse_button_pressed(MouseButton::Left) {
            message = None;
        }
        if is_quit_requested() {
            break;
        }
        clear_background(BLACK);
        let layout = canvas_layout(screen_width(), screen_height());
        let scale = layout.scale as f32;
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

        // Centred in virtual-canvas coordinates: (160 - 24) / 2, (144 - 24) / 2.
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
}
