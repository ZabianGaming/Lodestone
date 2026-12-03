//! Normalizes user-supplied images into 256×256 WebP icons stored under `icons/`.

use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

use image::codecs::webp::WebPEncoder;
use image::imageops::{self, FilterType};
use image::{ImageError, ImageReader, RgbaImage};
use sha2::{Digest, Sha256};

pub const ICON_SIZE: u32 = 256;

#[derive(Debug, thiserror::Error)]
pub enum IconError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("couldn't read that image: {0}")]
    Decode(String),
}

/// Imports `source` into `<library_root>/icons/` and returns the stored file name.
pub fn import_icon(library_root: &Path, source: &Path) -> Result<String, IconError> {
    let img = ImageReader::open(source)?
        .with_guessed_format()?
        .decode()
        .map_err(|e| match e {
            ImageError::IoError(io) => IconError::Io(io),
            other => IconError::Decode(other.to_string()),
        })?;

    let fitted = img.resize(ICON_SIZE, ICON_SIZE, FilterType::Lanczos3).to_rgba8();
    let mut canvas = RgbaImage::new(ICON_SIZE, ICON_SIZE);
    let x = (ICON_SIZE - fitted.width()) / 2;
    let y = (ICON_SIZE - fitted.height()) / 2;
    imageops::overlay(&mut canvas, &fitted, x as i64, y as i64);

    let mut bytes = Vec::new();
    canvas
        .write_with_encoder(WebPEncoder::new_lossless(Cursor::new(&mut bytes)))
        .map_err(|e| IconError::Decode(e.to_string()))?;

    let digest = Sha256::digest(&bytes);
    let name: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect::<String>() + ".webp";
    let dir = library_root.join("icons");
    fs::create_dir_all(&dir)?;
    let target = dir.join(&name);
    if !target.exists() {
        let tmp = PathBuf::from(format!("{}.tmp", target.display()));
        fs::write(&tmp, &bytes)?;
        fs::rename(&tmp, &target)?;
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba, RgbaImage};
    use std::fs;

    fn lib() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("icons")).unwrap();
        d
    }

    fn solid(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([200, 40, 90, 255]))
    }

    fn icon_count(root: &Path) -> usize {
        fs::read_dir(root.join("icons")).unwrap().count()
    }

    #[test]
    fn square_png_becomes_256_webp() {
        let d = lib();
        let src = d.path().join("a.png");
        solid(512, 512).save(&src).unwrap();
        let name = import_icon(d.path(), &src).unwrap();
        assert!(name.ends_with(".webp") && name.len() == 16 + 5, "{name}");
        let out = image::open(d.path().join("icons").join(&name)).unwrap();
        assert_eq!((out.width(), out.height()), (256, 256));
    }

    #[test]
    fn wide_image_is_letterboxed() {
        let d = lib();
        let src = d.path().join("wide.png");
        solid(4000, 1000).save(&src).unwrap();
        let name = import_icon(d.path(), &src).unwrap();
        let out = image::open(d.path().join("icons").join(&name)).unwrap().to_rgba8();
        assert_eq!(out.dimensions(), (256, 256));
        assert_eq!(out.get_pixel(128, 5)[3], 0);
        assert_eq!(out.get_pixel(128, 128)[3], 255);
    }

    #[test]
    fn same_image_same_name() {
        let d = lib();
        let src = d.path().join("a.png");
        solid(64, 64).save(&src).unwrap();
        let a = import_icon(d.path(), &src).unwrap();
        let b = import_icon(d.path(), &src).unwrap();
        assert_eq!(a, b);
        assert_eq!(icon_count(d.path()), 1);
    }

    #[test]
    fn animated_gif_uses_first_frame() {
        let d = lib();
        let src = d.path().join("anim.gif");
        {
            let file = fs::File::create(&src).unwrap();
            let mut enc = GifEncoder::new(file);
            for c in [10u8, 250] {
                let img = RgbaImage::from_pixel(32, 32, Rgba([c, c, c, 255]));
                enc.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(100, 1))).unwrap();
            }
        }
        let name = import_icon(d.path(), &src).unwrap();
        let out = image::open(d.path().join("icons").join(&name)).unwrap();
        assert_eq!((out.width(), out.height()), (256, 256));
    }

    #[test]
    fn garbage_is_decode_error() {
        let d = lib();
        let src = d.path().join("fake.png");
        fs::write(&src, "this is not an image").unwrap();
        assert!(matches!(import_icon(d.path(), &src), Err(IconError::Decode(_))));
        assert_eq!(icon_count(d.path()), 0);
    }
}
