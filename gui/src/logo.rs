// New in VI OpenWorld Radio, written by an AI (Claude).

//! A picture the player picks, made the size the game draws (256 x 256). Only square pictures are taken: nothing is
//! ever cut off.
use image::{imageops::FilterType, RgbaImage};
use std::path::Path;

pub const SIDE: u32 = 256;

pub fn load(path: &Path) -> Result<RgbaImage, String> {
    let picture = image::ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string())?
        .decode().map_err(|_| "that file is not a PNG, JPG, BMP, GIF or WebP picture".to_string())?;
    let (w, h) = (picture.width(), picture.height());
    if w != h || w == 0 { return Err(format!("the picture must be square, and this one is {w} x {h}")); }
    Ok(picture.resize_exact(SIDE, SIDE, FilterType::Lanczos3).to_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_square_pictures_are_taken_and_resized() {
        let dir = std::env::temp_dir().join(format!("ow_radio_logo_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |w, h| {
            let f = dir.join(format!("{w}x{h}.png"));
            RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255])).save(&f).unwrap();
            f
        };
        for side in [64, 256, 1000] { assert_eq!(load(&file(side, side)).unwrap().dimensions(), (SIDE, SIDE)); }
        for (w, h) in [(600, 200), (200, 600), (257, 256)] { assert!(load(&file(w, h)).unwrap_err().contains("must be square")); }
        assert!(load(&dir.join("none.png")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
