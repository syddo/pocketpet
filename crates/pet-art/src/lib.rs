//! Sprite and palette parsing, plus rendering to PNG. No window or clock.

use std::collections::BTreeMap;
use std::fmt;

pub const SPRITE_WIDTH: usize = 24;
pub const SPRITE_HEIGHT: usize = 24;
pub const MAX_COLOURS: usize = 8;
pub const FRAME_SEPARATOR: &str = "---";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub path: String,
    pub line: Option<usize>,
    pub message: String,
}

impl ParseError {
    fn new(path: &str, line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            path: path.to_string(),
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}: {}", self.path, self.message),
            None => write!(f, "{}: {}", self.path, self.message),
        }
    }
}

impl std::error::Error for ParseError {}

/// An RGBA colour, as used by the `image` crate.
pub type Rgba = [u8; 4];

/// A palette mapping single characters to colours. `.` is transparent and
/// is never stored here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Palette {
    colours: BTreeMap<char, Rgba>,
}

impl Palette {
    pub fn parse(path: &str, source: &str) -> Result<Self, ParseError> {
        let mut colours = BTreeMap::new();
        for (index, raw_line) in source.lines().enumerate() {
            let line_no = index + 1;
            if raw_line.trim().is_empty() {
                continue;
            }
            let mut parts = raw_line.split_whitespace();
            let (Some(ch_token), Some(hex), None) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    "expected `<char> #RRGGBB`",
                ));
            };
            let mut chars = ch_token.chars();
            let (Some(ch), None) = (chars.next(), chars.next()) else {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    format!("colour key must be a single character, got `{ch_token}`"),
                ));
            };
            if ch == '.' || ch == '-' {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    format!("`{ch}` is reserved and cannot be a colour"),
                ));
            }
            if colours.contains_key(&ch) {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    format!("duplicate palette character `{ch}`"),
                ));
            }
            let colour = parse_hex(path, line_no, hex)?;
            if colours.len() >= MAX_COLOURS {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    format!("palette has more than {MAX_COLOURS} colours"),
                ));
            }
            colours.insert(ch, colour);
        }
        if colours.is_empty() {
            return Err(ParseError::new(path, None, "palette has no colours"));
        }
        Ok(Self { colours })
    }

    pub fn get(&self, ch: char) -> Option<Rgba> {
        self.colours.get(&ch).copied()
    }

    pub fn len(&self) -> usize {
        self.colours.len()
    }

    pub fn is_empty(&self) -> bool {
        self.colours.is_empty()
    }
}

fn parse_hex(path: &str, line: usize, hex: &str) -> Result<Rgba, ParseError> {
    let digits = hex.strip_prefix('#').ok_or_else(|| {
        ParseError::new(
            path,
            Some(line),
            format!("colour `{hex}` must start with `#`"),
        )
    })?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ParseError::new(
            path,
            Some(line),
            format!("colour `{hex}` must be `#RRGGBB`"),
        ));
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).unwrap();
    Ok([byte(0), byte(2), byte(4), 255])
}

/// One animation frame: 24 rows of 24 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    rows: Vec<Vec<char>>,
}

impl Frame {
    pub fn width(&self) -> usize {
        SPRITE_WIDTH
    }

    pub fn height(&self) -> usize {
        SPRITE_HEIGHT
    }

    pub fn pixel(&self, x: usize, y: usize) -> Option<char> {
        self.rows.get(y).and_then(|row| row.get(x)).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub frames: Vec<Frame>,
}

impl Sprite {
    pub fn parse(path: &str, source: &str, palette: &Palette) -> Result<Self, ParseError> {
        let mut frames = Vec::new();
        let mut current: Vec<Vec<char>> = Vec::new();
        let mut frame_start_line = 1usize;

        for (index, line) in source.lines().enumerate() {
            let line_no = index + 1;
            if line == FRAME_SEPARATOR {
                frames.push(finish_frame(path, line_no, &mut current, frame_start_line)?);
                frame_start_line = line_no + 1;
                continue;
            }
            if line.is_empty() {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    "empty line inside sprite",
                ));
            }
            if line.chars().count() != SPRITE_WIDTH {
                return Err(ParseError::new(
                    path,
                    Some(line_no),
                    format!(
                        "expected {SPRITE_WIDTH} characters, got {}",
                        line.chars().count()
                    ),
                ));
            }
            let mut row = Vec::with_capacity(SPRITE_WIDTH);
            for ch in line.chars() {
                if ch != '.' && palette.get(ch).is_none() {
                    return Err(ParseError::new(
                        path,
                        Some(line_no),
                        format!("unknown character `{ch}` (not in palette)"),
                    ));
                }
                row.push(ch);
            }
            current.push(row);
        }
        frames.push(finish_frame(
            path,
            source.lines().count().max(1),
            &mut current,
            frame_start_line,
        )?);
        Ok(Self { frames })
    }
}

fn finish_frame(
    path: &str,
    end_line: usize,
    current: &mut Vec<Vec<char>>,
    start_line: usize,
) -> Result<Frame, ParseError> {
    if current.is_empty() {
        return Err(ParseError::new(
            path,
            Some(end_line),
            "empty frame (expected a `---` separator between frames)",
        ));
    }
    if current.len() != SPRITE_HEIGHT {
        return Err(ParseError::new(
            path,
            Some(end_line),
            format!(
                "frame starting at line {start_line} has {} rows, expected {SPRITE_HEIGHT}",
                current.len()
            ),
        ));
    }
    Ok(Frame {
        rows: std::mem::take(current),
    })
}

/// Render frames side by side, each source pixel becoming a `scale` x
/// `scale` block, on a transparent background.
///
/// Only available with the `png` feature, which the `render` binary enables;
/// `pet-app` does not need it and so does not pull in the `image` crate.
#[cfg(feature = "png")]
pub fn render_png(sprite: &Sprite, palette: &Palette, scale: u32) -> image::RgbaImage {
    let frame_w = (SPRITE_WIDTH as u32) * scale;
    let width = frame_w * sprite.frames.len() as u32;
    let height = (SPRITE_HEIGHT as u32) * scale;
    let mut img = image::RgbaImage::from_pixel(width, height, image::Rgba([0, 0, 0, 0]));
    for (frame_index, frame) in sprite.frames.iter().enumerate() {
        for y in 0..SPRITE_HEIGHT {
            for x in 0..SPRITE_WIDTH {
                let ch = frame.pixel(x, y).unwrap_or('.');
                if ch == '.' {
                    continue;
                }
                let Some([r, g, b, a]) = palette.get(ch) else {
                    continue;
                };
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = frame_index as u32 * frame_w + x as u32 * scale + dx;
                        let py = y as u32 * scale + dy;
                        img.put_pixel(px, py, image::Rgba([r, g, b, a]));
                    }
                }
            }
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PALETTE: &str =
        "K #26201B\nB #C68A4B\nL #F3E3C0\nD #7A4A22\nR #D64A35\nP #E88AA0\n";
    const DOTS: &str = "........................";

    fn valid_palette() -> Palette {
        Palette::parse("assets/palette.txt", VALID_PALETTE).unwrap()
    }

    fn frame_text(fill: char) -> String {
        std::iter::repeat_n(fill, SPRITE_HEIGHT)
            .map(|_| ".".repeat(SPRITE_WIDTH - 1) + &fill.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn parses_valid_two_frame_sprite() {
        let source = format!("{}\n---\n{}", frame_text('B'), frame_text('L'));
        let sprite = Sprite::parse("assets/dog/idle.sprite", &source, &valid_palette()).unwrap();
        assert_eq!(sprite.frames.len(), 2);
        assert_eq!(sprite.frames[0].pixel(23, 0), Some('B'));
        assert_eq!(sprite.frames[1].pixel(23, 23), Some('L'));
    }

    #[test]
    fn palette_rejects_duplicate_character() {
        let err = Palette::parse("p.txt", "K #000000\nK #FFFFFF\n").unwrap_err();
        assert!(err.to_string().contains("p.txt:2"));
        assert!(err.to_string().contains("duplicate"));
    }

    #[test]
    fn palette_rejects_reserved_and_bad_hex() {
        assert!(Palette::parse("p.txt", ". #000000\n").is_err());
        assert!(Palette::parse("p.txt", "- #000000\n").is_err());
        assert!(Palette::parse("p.txt", "K 000000\n").is_err());
        assert!(Palette::parse("p.txt", "K #12345\n").is_err());
        assert!(Palette::parse("p.txt", "K #GGGGGG\n").is_err());
        assert!(Palette::parse("p.txt", "KK #000000\n").is_err());
    }

    #[test]
    fn palette_rejects_more_than_eight_colours() {
        let mut source = String::new();
        for ch in 'A'..='I' {
            source.push_str(&format!("{ch} #000000\n"));
        }
        let err = Palette::parse("p.txt", &source).unwrap_err();
        assert!(err.to_string().contains("more than 8"));
    }

    #[test]
    fn palette_ignores_blank_lines() {
        let palette = Palette::parse("p.txt", "\nK #010203\n\n").unwrap();
        assert_eq!(palette.get('K'), Some([1, 2, 3, 255]));
    }

    #[test]
    fn sprite_rejects_wrong_width_naming_file_and_line() {
        let source = format!("{DOTS}\nshort");
        let err = Sprite::parse("idle.sprite", &source, &valid_palette()).unwrap_err();
        assert!(err.to_string().contains("idle.sprite:2"));
    }

    #[test]
    fn sprite_rejects_wrong_height() {
        let source = format!("{}\n---\n{}", frame_text('B'), DOTS);
        let err = Sprite::parse("idle.sprite", &source, &valid_palette()).unwrap_err();
        assert!(err.to_string().contains("expected 24"));
    }

    #[test]
    fn sprite_rejects_unknown_character() {
        let source = format!("{}Z", &DOTS[..23]);
        let err = Sprite::parse("idle.sprite", &source, &valid_palette()).unwrap_err();
        assert!(err.to_string().contains("unknown character `Z`"));
    }

    #[test]
    fn sprite_rejects_empty_frame_and_separator_at_start() {
        assert!(Sprite::parse("idle.sprite", "---\n", &valid_palette()).is_err());
        assert!(Sprite::parse("idle.sprite", "", &valid_palette()).is_err());
    }

    #[cfg(feature = "png")]
    #[test]
    fn render_scales_side_by_side_on_transparent_background() {
        let source = format!("{}\n---\n{}", frame_text('B'), frame_text('L'));
        let sprite = Sprite::parse("idle.sprite", &source, &valid_palette()).unwrap();
        let img = render_png(&sprite, &valid_palette(), 10);
        assert_eq!((img.width(), img.height()), (480, 240));
        assert_eq!(img.get_pixel(0, 0), &image::Rgba([0, 0, 0, 0]));
        // First column of frame 1 is '.'; last column is 'B' (tan, opaque).
        assert_eq!(img.get_pixel(230, 0), &image::Rgba([0xC6, 0x8A, 0x4B, 255]));
        // Frame 2 starts at x=240.
        assert_eq!(img.get_pixel(470, 0), &image::Rgba([0xF3, 0xE3, 0xC0, 255]));
    }
}
