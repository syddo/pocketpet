//! Pure presentation helpers for the M4 UI: stat-bar geometry, animation
//! selection, and button rectangles / hit-testing. No drawing happens here
//! and no state changes; the drawing loop uses these helpers.

use pet_core::{Pet, MAX_STAT, MIN_STAT};

use super::{CANVAS_HEIGHT, CANVAS_WIDTH};

/// A rectangle in virtual-canvas coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// Half-open containment: left/top inclusive, right/bottom exclusive.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

pub const BAR_X: f32 = 32.0;
pub const BAR_WIDTH: f32 = 120.0;
pub const BAR_HEIGHT: f32 = 6.0;
pub const BAR_TOP: f32 = 6.0;
pub const BAR_PITCH: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatBar {
    Fullness,
    Happiness,
    Cleanliness,
    Health,
}

impl StatBar {
    pub fn all() -> [StatBar; 4] {
        [
            StatBar::Fullness,
            StatBar::Happiness,
            StatBar::Cleanliness,
            StatBar::Health,
        ]
    }

    pub fn rect(self) -> Rect {
        let row = match self {
            StatBar::Fullness => 0,
            StatBar::Happiness => 1,
            StatBar::Cleanliness => 2,
            StatBar::Health => 3,
        };
        Rect {
            x: BAR_X,
            y: BAR_TOP + row as f32 * BAR_PITCH,
            width: BAR_WIDTH,
            height: BAR_HEIGHT,
        }
    }
}

/// Filled width for a fixed-point stat on a track of `track_width`.
/// Out-of-range stats clamp to the ends of the track.
pub fn bar_width(stat: i32, track_width: f32) -> f32 {
    if !track_width.is_finite() || track_width <= 0.0 {
        return 0.0;
    }
    stat.clamp(MIN_STAT, MAX_STAT) as f32 / MAX_STAT as f32 * track_width
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnimationState {
    pub rehomed: bool,
    pub sitter: bool,
    pub asleep: bool,
    pub calling: bool,
    pub eating: bool,
    pub sick: bool,
    pub confused: bool,
    pub sitting: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Animation {
    Idle,
    Eat,
    Sleep,
    Sick,
    Rehomed,
    Sitter,
    Calling,
    Confused,
    Sit,
}

/// Priority, highest first: rehomed > sitter > asleep > calling > eating >
/// sick > confused > sit > idle.
pub fn select_animation(state: AnimationState) -> Animation {
    if state.rehomed {
        Animation::Rehomed
    } else if state.sitter {
        Animation::Sitter
    } else if state.asleep {
        Animation::Sleep
    } else if state.calling {
        Animation::Calling
    } else if state.eating {
        Animation::Eat
    } else if state.sick {
        Animation::Sick
    } else if state.confused {
        Animation::Confused
    } else if state.sitting {
        Animation::Sit
    } else {
        Animation::Idle
    }
}

/// Training points needed before the pet learns to sit.
pub const SIT_MIN_TRAINING_POINTS: u32 = 3;

pub fn can_sit(training_points: u32) -> bool {
    training_points >= SIT_MIN_TRAINING_POINTS
}

pub fn animation_state_for(
    pet: &Pet,
    now: i64,
    utc_offset_seconds: i32,
    eating: bool,
    calling: bool,
    confused: bool,
    sitting: bool,
) -> AnimationState {
    AnimationState {
        rehomed: pet.is_rehomed(),
        sitter: pet.is_sitter_active(),
        asleep: Pet::is_asleep_at(now, utc_offset_seconds),
        calling,
        eating,
        sick: pet.is_sick(),
        confused,
        sitting,
    }
}

/// Prompt shown while a call is active.
pub const CALL_PROMPT: &str = "Calling! Press T or Train.";
/// One-line hint shown when Train is used while the pet is not calling.
pub const NOT_CALLING_HINT: &str = "Not calling - try Train when the pet calls.";

pub const BUTTON_WIDTH: f32 = 74.0;
pub const BUTTON_HEIGHT: f32 = 16.0;
pub const BUTTON_TOP: f32 = 108.0;
pub const BUTTON_PITCH: f32 = 18.0;
pub const BUTTON_LEFT_X: f32 = 4.0;
pub const BUTTON_RIGHT_X: f32 = 82.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Feed,
    Play,
    Clean,
    Medicine,
}

impl Button {
    pub fn all() -> [Button; 4] {
        [Button::Feed, Button::Play, Button::Clean, Button::Medicine]
    }

    pub fn rect(self) -> Rect {
        let (x, y) = match self {
            Button::Feed => (BUTTON_LEFT_X, BUTTON_TOP),
            Button::Play => (BUTTON_RIGHT_X, BUTTON_TOP),
            Button::Clean => (BUTTON_LEFT_X, BUTTON_TOP + BUTTON_PITCH),
            Button::Medicine => (BUTTON_RIGHT_X, BUTTON_TOP + BUTTON_PITCH),
        };
        Rect {
            x,
            y,
            width: BUTTON_WIDTH,
            height: BUTTON_HEIGHT,
        }
    }
}

/// The button under a virtual-canvas point, if any.
pub fn button_at(x: f32, y: f32) -> Option<Button> {
    Button::all().into_iter().find(|b| b.rect().contains(x, y))
}

/// Convert a screen point to virtual-canvas coordinates, or `None` when the
/// point falls outside the canvas (letterbox area or beyond a cropped edge).
pub fn to_virtual(
    scale: f32,
    origin_x: f32,
    origin_y: f32,
    screen_x: f32,
    screen_y: f32,
) -> Option<(f32, f32)> {
    if !scale.is_finite() || scale <= 0.0 || !screen_x.is_finite() || !screen_y.is_finite() {
        return None;
    }
    let x = (screen_x - origin_x) / scale;
    let y = (screen_y - origin_y) / scale;
    if x < 0.0 || x >= CANVAS_WIDTH || y < 0.0 || y >= CANVAS_HEIGHT {
        None
    } else {
        Some((x, y))
    }
}

pub fn button_at_screen(
    scale: f32,
    origin_x: f32,
    origin_y: f32,
    screen_x: f32,
    screen_y: f32,
) -> Option<Button> {
    to_virtual(scale, origin_x, origin_y, screen_x, screen_y).and_then(|(x, y)| button_at(x, y))
}

pub const SITTER_BUTTON_X: f32 = 4.0;
pub const SITTER_BUTTON_Y: f32 = 90.0;
pub const SITTER_BUTTON_WIDTH: f32 = 74.0;
pub const SITTER_BUTTON_HEIGHT: f32 = 14.0;
pub const TRAIN_BUTTON_X: f32 = 82.0;
pub const TRAIN_BUTTON_Y: f32 = 90.0;
pub const TRAIN_BUTTON_WIDTH: f32 = 74.0;
pub const TRAIN_BUTTON_HEIGHT: f32 = 14.0;

/// The pet-sitter button, on the left of the row in the gap between the
/// ground and the care buttons. The Train button sits on its right. Its
/// label depends on whether sitter mode is active.
pub fn sitter_button_rect() -> Rect {
    Rect {
        x: SITTER_BUTTON_X,
        y: SITTER_BUTTON_Y,
        width: SITTER_BUTTON_WIDTH,
        height: SITTER_BUTTON_HEIGHT,
    }
}

/// The Train button, on the right of the sitter row.
pub fn train_button_rect() -> Rect {
    Rect {
        x: TRAIN_BUTTON_X,
        y: TRAIN_BUTTON_Y,
        width: TRAIN_BUTTON_WIDTH,
        height: TRAIN_BUTTON_HEIGHT,
    }
}

pub fn train_button_label() -> &'static str {
    "Train"
}

pub fn train_button_at(x: f32, y: f32) -> bool {
    train_button_rect().contains(x, y)
}

pub fn train_button_at_screen(
    scale: f32,
    origin_x: f32,
    origin_y: f32,
    screen_x: f32,
    screen_y: f32,
) -> bool {
    to_virtual(scale, origin_x, origin_y, screen_x, screen_y)
        .is_some_and(|(x, y)| train_button_at(x, y))
}

pub fn sitter_button_label(sitter_active: bool) -> &'static str {
    if sitter_active {
        "I'm home"
    } else {
        "Pet sitter"
    }
}

pub fn sitter_button_at(x: f32, y: f32) -> bool {
    sitter_button_rect().contains(x, y)
}

pub fn sitter_button_at_screen(
    scale: f32,
    origin_x: f32,
    origin_y: f32,
    screen_x: f32,
    screen_y: f32,
) -> bool {
    to_virtual(scale, origin_x, origin_y, screen_x, screen_y)
        .is_some_and(|(x, y)| sitter_button_at(x, y))
}

pub const CONFIRMATION_PANEL_X: f32 = 25.0;
pub const CONFIRMATION_PANEL_Y: f32 = 48.0;
pub const CONFIRMATION_PANEL_WIDTH: f32 = 110.0;
pub const CONFIRMATION_PANEL_HEIGHT: f32 = 52.0;
pub const CONFIRMATION_BUTTON_Y: f32 = 84.0;
pub const CONFIRMATION_BUTTON_WIDTH: f32 = 48.0;
pub const CONFIRMATION_BUTTON_HEIGHT: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SitterConfirmationButton {
    Confirm,
    Cancel,
}

pub fn confirmation_panel_rect() -> Rect {
    Rect {
        x: CONFIRMATION_PANEL_X,
        y: CONFIRMATION_PANEL_Y,
        width: CONFIRMATION_PANEL_WIDTH,
        height: CONFIRMATION_PANEL_HEIGHT,
    }
}

pub fn confirmation_button_rect(button: SitterConfirmationButton) -> Rect {
    let x = match button {
        SitterConfirmationButton::Confirm => CONFIRMATION_PANEL_X + 6.0,
        SitterConfirmationButton::Cancel => {
            CONFIRMATION_PANEL_X + CONFIRMATION_PANEL_WIDTH - CONFIRMATION_BUTTON_WIDTH - 6.0
        }
    };
    Rect {
        x,
        y: CONFIRMATION_BUTTON_Y,
        width: CONFIRMATION_BUTTON_WIDTH,
        height: CONFIRMATION_BUTTON_HEIGHT,
    }
}

pub fn confirmation_button_at(x: f32, y: f32) -> Option<SitterConfirmationButton> {
    [
        SitterConfirmationButton::Confirm,
        SitterConfirmationButton::Cancel,
    ]
    .into_iter()
    .find(|b| confirmation_button_rect(*b).contains(x, y))
}

pub fn confirmation_button_at_screen(
    scale: f32,
    origin_x: f32,
    origin_y: f32,
    screen_x: f32,
    screen_y: f32,
) -> Option<SitterConfirmationButton> {
    to_virtual(scale, origin_x, origin_y, screen_x, screen_y)
        .and_then(|(x, y)| confirmation_button_at(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pet_core::{DOG, STAT_SCALE};

    const T_08: i64 = 1_767_254_400;
    const HOUR: i64 = 3600;

    #[allow(clippy::too_many_arguments)]
    fn state(
        rehomed: bool,
        sitter: bool,
        asleep: bool,
        calling: bool,
        eating: bool,
        sick: bool,
        confused: bool,
        sitting: bool,
    ) -> AnimationState {
        AnimationState {
            rehomed,
            sitter,
            asleep,
            calling,
            eating,
            sick,
            confused,
            sitting,
        }
    }

    #[test]
    fn bar_width_maps_the_stat_scale_onto_the_track() {
        assert_eq!(bar_width(0, 120.0), 0.0);
        assert_eq!(bar_width(MAX_STAT, 120.0), 120.0);
        assert_eq!(bar_width(MAX_STAT / 2, 120.0), 60.0);
        assert_eq!(bar_width(MAX_STAT / 4, 80.0), 20.0);
        assert!((bar_width(30 * STAT_SCALE, 120.0) - 36.0).abs() < 0.001);
    }

    #[test]
    fn bar_width_clamps_out_of_range_stats_and_tracks() {
        assert_eq!(bar_width(-1, 120.0), 0.0);
        assert_eq!(bar_width(MAX_STAT + 1, 120.0), 120.0);
        assert_eq!(bar_width(MAX_STAT, 0.0), 0.0);
        assert_eq!(bar_width(MAX_STAT, -10.0), 0.0);
    }

    #[test]
    fn stat_bar_rects_stack_at_the_top_inside_the_canvas() {
        let rects: Vec<Rect> = StatBar::all().iter().map(|b| b.rect()).collect();
        assert_eq!(
            rects[0],
            Rect {
                x: 32.0,
                y: 6.0,
                width: 120.0,
                height: 6.0
            }
        );
        assert_eq!(rects[3].y, 30.0);
        for r in &rects {
            assert!(r.x >= 0.0 && r.y >= 0.0);
            assert!(r.x + r.width <= CANVAS_WIDTH && r.y + r.height <= CANVAS_HEIGHT);
        }
    }

    #[test]
    fn animation_priority_is_full_spec_order() {
        // Each flag in turn, alone, selects its own animation.
        assert_eq!(
            select_animation(state(
                false, false, false, false, false, false, false, false
            )),
            Animation::Idle
        );
        assert_eq!(
            select_animation(state(false, false, false, false, false, false, false, true)),
            Animation::Sit
        );
        assert_eq!(
            select_animation(state(false, false, false, false, false, false, true, true)),
            Animation::Confused
        );
        assert_eq!(
            select_animation(state(false, false, false, false, false, true, true, true)),
            Animation::Sick
        );
        assert_eq!(
            select_animation(state(false, false, false, false, true, true, true, true)),
            Animation::Eat
        );
        assert_eq!(
            select_animation(state(false, false, false, true, true, true, true, true)),
            Animation::Calling
        );
        assert_eq!(
            select_animation(state(false, false, true, true, true, true, true, true)),
            Animation::Sleep
        );
        assert_eq!(
            select_animation(state(false, true, true, true, true, true, true, true)),
            Animation::Sitter
        );
        assert_eq!(
            select_animation(state(true, true, true, true, true, true, true, true)),
            Animation::Rehomed
        );
        // Confused beats sit, but not sick; sit beats only idle.
        assert_eq!(
            select_animation(state(false, false, false, false, false, true, true, true)),
            Animation::Sick
        );
        assert_eq!(
            select_animation(state(false, false, false, true, false, true, true, true)),
            Animation::Calling
        );
    }

    #[test]
    fn sit_requires_three_training_points_and_prompts_mention_train() {
        assert!(!can_sit(0));
        assert!(!can_sit(SIT_MIN_TRAINING_POINTS - 1));
        assert!(can_sit(SIT_MIN_TRAINING_POINTS));
        assert!(can_sit(SIT_MIN_TRAINING_POINTS + 1));
        assert!(CALL_PROMPT.contains("Train"));
        assert!(NOT_CALLING_HINT.starts_with("Not calling"));
    }

    #[test]
    fn animation_state_for_derives_from_the_pet_and_clock() {
        let pet = Pet::new(DOG, T_08);
        assert_eq!(
            select_animation(animation_state_for(
                &pet, T_08, 0, false, false, false, false
            )),
            Animation::Idle
        );
        assert_eq!(
            select_animation(animation_state_for(
                &pet,
                T_08 + 14 * HOUR,
                0,
                false,
                false,
                false,
                false
            )),
            Animation::Sleep
        );
        assert_eq!(
            select_animation(animation_state_for(
                &pet, T_08, 0, true, false, false, false
            )),
            Animation::Eat
        );
        assert_eq!(
            select_animation(animation_state_for(
                &pet, T_08, 0, false, true, false, false
            )),
            Animation::Calling
        );
        assert_eq!(
            select_animation(animation_state_for(
                &pet, T_08, 0, false, false, true, false
            )),
            Animation::Confused
        );
        assert_eq!(
            select_animation(animation_state_for(
                &pet, T_08, 0, false, false, false, true
            )),
            Animation::Sit
        );
        // Calling beats eating/sick/confused/sit; confused beats sit.
        assert_eq!(
            select_animation(animation_state_for(&pet, T_08, 0, true, true, true, true)),
            Animation::Calling
        );
        assert_eq!(
            select_animation(animation_state_for(&pet, T_08, 0, false, false, true, true)),
            Animation::Confused
        );

        let mut sick = Pet::new(DOG, T_08);
        sick.advance_to(T_08 + 48 * HOUR, 0);
        assert!(sick.is_sick() && Pet::is_awake_at(T_08 + 48 * HOUR, 0));
        assert_eq!(
            select_animation(animation_state_for(
                &sick,
                T_08 + 48 * HOUR,
                0,
                false,
                false,
                false,
                false
            )),
            Animation::Sick
        );
        assert_eq!(
            select_animation(animation_state_for(
                &sick,
                T_08 + 48 * HOUR,
                0,
                true,
                false,
                false,
                false
            )),
            Animation::Eat
        );

        let mut with_sitter = Pet::new(DOG, T_08);
        with_sitter.start_sitter(T_08, 0).unwrap();
        assert_eq!(
            select_animation(animation_state_for(
                &with_sitter,
                T_08 + 14 * HOUR,
                0,
                false,
                false,
                false,
                false,
            )),
            Animation::Sitter
        );

        let mut rehomed = Pet::new(DOG, T_08);
        rehomed.advance_to(T_08 + 72 * HOUR, 0);
        assert!(rehomed.is_rehomed());
        assert_eq!(
            select_animation(animation_state_for(
                &rehomed,
                T_08 + 72 * HOUR,
                0,
                false,
                false,
                false,
                false
            )),
            Animation::Rehomed
        );
    }

    #[test]
    fn button_rects_are_fixed_inside_the_canvas() {
        assert_eq!(
            Button::Feed.rect(),
            Rect {
                x: 4.0,
                y: 108.0,
                width: 74.0,
                height: 16.0
            }
        );
        assert_eq!(Button::Play.rect().x, 82.0);
        assert_eq!(Button::Clean.rect().y, 126.0);
        assert_eq!(
            Button::Medicine.rect(),
            Rect {
                x: 82.0,
                y: 126.0,
                width: 74.0,
                height: 16.0
            }
        );
        for b in Button::all() {
            let r = b.rect();
            assert!(
                r.x >= 0.0
                    && r.y >= 0.0
                    && r.x + r.width <= CANVAS_WIDTH
                    && r.y + r.height <= CANVAS_HEIGHT
            );
        }
    }

    #[test]
    fn button_at_hits_centres_and_uses_half_open_edges() {
        assert_eq!(button_at(41.0, 116.0), Some(Button::Feed));
        assert_eq!(button_at(119.0, 116.0), Some(Button::Play));
        assert_eq!(button_at(41.0, 134.0), Some(Button::Clean));
        assert_eq!(button_at(119.0, 134.0), Some(Button::Medicine));
        assert_eq!(button_at(4.0, 108.0), Some(Button::Feed));
        assert_eq!(button_at(78.0, 116.0), None);
        assert_eq!(button_at(41.0, 124.0), None);
        assert_eq!(button_at(80.0, 116.0), None);
        assert_eq!(button_at(41.0, 100.0), None);
    }

    #[test]
    fn sitter_and_train_share_a_row_left_and_right() {
        assert_eq!(
            sitter_button_rect(),
            Rect {
                x: 4.0,
                y: 90.0,
                width: 74.0,
                height: 14.0,
            }
        );
        assert_eq!(
            train_button_rect(),
            Rect {
                x: 82.0,
                y: 90.0,
                width: 74.0,
                height: 14.0,
            }
        );
        assert_eq!(sitter_button_label(false), "Pet sitter");
        assert_eq!(sitter_button_label(true), "I'm home");
        assert_eq!(train_button_label(), "Train");
        for rect in [sitter_button_rect(), train_button_rect()] {
            assert!(
                rect.x >= 0.0
                    && rect.y >= 0.0
                    && rect.x + rect.width <= CANVAS_WIDTH
                    && rect.y + rect.height <= CANVAS_HEIGHT
            );
        }
        // The two rects meet the same row without overlapping or touching.
        assert_eq!(sitter_button_rect().y, train_button_rect().y);
        assert_eq!(sitter_button_rect().height, train_button_rect().height);
        assert!(sitter_button_rect().x + sitter_button_rect().width < train_button_rect().x);
        // Hit-testing: centres and half-open edges.
        assert!(sitter_button_at(41.0, 97.0));
        assert!(sitter_button_at(4.0, 90.0));
        assert!(!sitter_button_at(78.0, 97.0));
        assert!(!sitter_button_at(80.0, 97.0));
        assert!(!sitter_button_at(41.0, 104.0));
        assert!(train_button_at(119.0, 97.0));
        assert!(train_button_at(82.0, 90.0));
        assert!(!train_button_at(156.0, 97.0));
        assert!(!train_button_at(80.0, 97.0));
        assert!(!train_button_at(119.0, 104.0));
        // After a resize, the same virtual points are found on screen.
        assert!(sitter_button_at_screen(4.0, 80.0, 12.0, 244.0, 400.0));
        assert!(train_button_at_screen(4.0, 80.0, 12.0, 556.0, 400.0));
        assert!(!sitter_button_at_screen(4.0, 80.0, 12.0, 556.0, 400.0));
        assert!(!train_button_at_screen(4.0, 80.0, 12.0, 244.0, 400.0));
        assert!(!sitter_button_at_screen(4.0, 80.0, 12.0, 400.0, 428.0));
        assert!(!train_button_at_screen(4.0, 80.0, 12.0, 400.0, 428.0));
        assert!(!sitter_button_at_screen(4.0, 0.0, 0.0, 0.0, 0.0));
        assert!(!train_button_at_screen(4.0, 0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn confirmation_panel_and_buttons_are_inside_the_canvas() {
        let panel = confirmation_panel_rect();
        assert_eq!(
            panel,
            Rect {
                x: 25.0,
                y: 48.0,
                width: 110.0,
                height: 52.0,
            }
        );
        assert_eq!(
            confirmation_button_rect(SitterConfirmationButton::Confirm),
            Rect {
                x: 31.0,
                y: 84.0,
                width: 48.0,
                height: 14.0,
            }
        );
        assert_eq!(
            confirmation_button_rect(SitterConfirmationButton::Cancel),
            Rect {
                x: 81.0,
                y: 84.0,
                width: 48.0,
                height: 14.0,
            }
        );
        for rect in [
            panel,
            confirmation_button_rect(SitterConfirmationButton::Confirm),
            confirmation_button_rect(SitterConfirmationButton::Cancel),
        ] {
            assert!(rect.x >= 0.0 && rect.y >= 0.0);
            assert!(rect.x + rect.width <= CANVAS_WIDTH && rect.y + rect.height <= CANVAS_HEIGHT);
        }
        assert_eq!(
            confirmation_button_at(55.0, 91.0),
            Some(SitterConfirmationButton::Confirm)
        );
        assert_eq!(
            confirmation_button_at(105.0, 91.0),
            Some(SitterConfirmationButton::Cancel)
        );
        assert_eq!(confirmation_button_at(80.0, 91.0), None);
        assert_eq!(
            confirmation_button_at_screen(4.0, 80.0, 12.0, 300.0, 376.0),
            Some(SitterConfirmationButton::Confirm)
        );
        assert_eq!(
            confirmation_button_at_screen(4.0, 80.0, 12.0, 300.0, 432.0),
            None
        );
    }

    #[test]
    fn screen_points_map_through_scale_and_origin_after_resize() {
        assert_eq!(
            button_at_screen(4.0, 0.0, 0.0, 164.0, 464.0),
            Some(Button::Feed)
        );
        assert_eq!(
            button_at_screen(4.0, 80.0, 12.0, 244.0, 476.0),
            Some(Button::Feed)
        );
        assert_eq!(
            button_at_screen(1.0, -30.0, -22.0, 11.0, 94.0),
            Some(Button::Feed)
        );
        assert_eq!(button_at_screen(1.0, -30.0, -22.0, 0.0, 0.0), None);
        assert_eq!(to_virtual(4.0, 0.0, 0.0, 640.0, 10.0), None);
        assert_eq!(to_virtual(0.0, 0.0, 0.0, 10.0, 10.0), None);
    }
}
