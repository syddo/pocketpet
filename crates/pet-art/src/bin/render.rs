//! `render -- <file>`: render a `.sprite` file to a PNG next to it.
//! Frames are drawn side by side, scaled 10x, on a transparent background.
//! The palette is `palette.txt` in the sprite's directory, or in its parent.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pet_art::{Palette, Sprite};

const SCALE: u32 = 10;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--") {
        args.remove(0);
    }
    if args.len() != 1 {
        eprintln!("usage: render -- <file>");
        return ExitCode::from(2);
    }
    match run(Path::new(&args[0])) {
        Ok(output) => {
            println!("wrote {}", output.display());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(sprite_path: &Path) -> Result<PathBuf, String> {
    let palette_path = find_palette(sprite_path)
        .ok_or_else(|| format!("no palette.txt found next to {}", sprite_path.display()))?;
    let palette_source = fs::read_to_string(&palette_path)
        .map_err(|e| format!("{}: {e}", palette_path.display()))?;
    let palette = Palette::parse(&palette_path.display().to_string(), &palette_source)
        .map_err(|e| e.to_string())?;

    let source =
        fs::read_to_string(sprite_path).map_err(|e| format!("{}: {e}", sprite_path.display()))?;
    let sprite = Sprite::parse(&sprite_path.display().to_string(), &source, &palette)
        .map_err(|e| e.to_string())?;

    let output = sprite_path.with_extension("png");
    pet_art::render_png(&sprite, &palette, SCALE)
        .save(&output)
        .map_err(|e| format!("{}: {e}", output.display()))?;
    Ok(output)
}

fn find_palette(sprite_path: &Path) -> Option<PathBuf> {
    let mut dir = sprite_path.parent().map(Path::to_path_buf)?;
    loop {
        let candidate = dir.join("palette.txt");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}
