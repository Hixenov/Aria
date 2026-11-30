//! A picture of the user's own behind the pages (since 0.5.7), and behind the full-screen
//! record if they like: decoded off the UI thread, drawn to cover its place, under a veil of
//! the scheme's background so the text on it stays readable.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, pos2};

/// The longest side a picture is kept at: larger ones are scaled down.
const LONGEST: u32 = 2560;

/// The pictures Aria takes for a background, by extension.
pub const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "bmp"];

pub struct Backdrop {
    /// The file asked for last.
    wanted: Option<PathBuf>,
    texture: Option<(PathBuf, TextureHandle)>,
    sender: Sender<(PathBuf, Option<ColorImage>)>,
    arrived: Receiver<(PathBuf, Option<ColorImage>)>,
}

impl Default for Backdrop {
    fn default() -> Self {
        let (sender, arrived) = channel();
        Self {
            wanted: None,
            texture: None,
            sender,
            arrived,
        }
    }
}

impl Backdrop {
    /// The picture of `file`, once decoded; `None` asks for nothing and drops the last one.
    pub fn texture(&mut self, ctx: &egui::Context, file: Option<&Path>) -> Option<&TextureHandle> {
        let Some(file) = file else {
            self.wanted = None;
            self.texture = None;
            return None;
        };
        if self.wanted.as_deref() != Some(file) {
            self.wanted = Some(file.to_path_buf());
            let (path, sender, wake) = (file.to_path_buf(), self.sender.clone(), ctx.clone());
            let spawned = std::thread::Builder::new()
                .name("aria-backdrop".to_owned())
                .spawn(move || {
                    let image = decode(&path);
                    let _ = sender.send((path, image));
                    wake.request_repaint();
                });
            if let Err(error) = spawned {
                tracing::warn!(%error, "the background picture could not be read");
            }
        }
        while let Ok((path, image)) = self.arrived.try_recv() {
            if self.wanted.as_deref() != Some(path.as_path()) {
                continue;
            }
            match image {
                Some(image) => {
                    let texture = ctx.load_texture("aria-backdrop", image, TextureOptions::LINEAR);
                    self.texture = Some((path, texture));
                }
                None => {
                    tracing::warn!("the background picture could not be decoded");
                    self.texture = None;
                }
            }
        }
        self.texture
            .as_ref()
            .filter(|(path, _)| path == file)
            .map(|(_, texture)| texture)
    }
}

/// The picture at `path`, its longest side at most [`LONGEST`].
fn decode(path: &Path) -> Option<ColorImage> {
    let image = image::open(path).ok()?;
    let image = if image.width().max(image.height()) > LONGEST {
        image.resize(LONGEST, LONGEST, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgba = image.into_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

/// `texture` over all of `rect`, its middle cut to `rect`'s shape, then `veil` over it.
pub fn paint(painter: &Painter, rect: Rect, texture: &TextureHandle, veil: Color32) {
    let [w, h] = texture.size();
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let image = w / h;
    let place = (rect.width() / rect.height().max(1.0)).max(f32::EPSILON);
    let (kx, ky) = if image > place {
        (place / image, 1.0)
    } else {
        (1.0, image / place)
    };
    let uv = Rect::from_min_max(
        pos2((1.0 - kx) / 2.0, (1.0 - ky) / 2.0),
        pos2((1.0 + kx) / 2.0, (1.0 + ky) / 2.0),
    );
    painter.image(texture.id(), rect, uv, Color32::WHITE);
    painter.rect_filled(rect, 0.0, veil);
}

/// The veil over a picture: `bg` at `dim` (0 to 1) of its strength.
pub fn veil(bg: Color32, dim: f32) -> Color32 {
    let alpha = (dim.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_picture_is_scaled_down_and_a_broken_one_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.png");
        image::RgbaImage::from_pixel(4000, 1000, image::Rgba([10, 20, 30, 255]))
            .save(&big)
            .unwrap();
        let image = decode(&big).unwrap();
        assert_eq!(image.size, [LONGEST as usize, (LONGEST / 4) as usize]);
        let broken = dir.path().join("broken.png");
        std::fs::write(&broken, b"not a picture").unwrap();
        assert!(decode(&broken).is_none());
        assert!(decode(&dir.path().join("missing.png")).is_none());
    }

    #[test]
    fn every_offered_picture_type_decodes() {
        let dir = tempfile::tempdir().unwrap();
        for extension in EXTENSIONS {
            let file = dir.path().join(format!("p.{extension}"));
            image::RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]))
                .save(&file)
                .unwrap_or_else(|e| panic!("{extension}: {e}"));
            assert!(decode(&file).is_some(), "{extension}");
        }
    }

    #[test]
    fn the_veil_is_the_background_at_the_dim() {
        let bg = Color32::from_rgb(10, 20, 30);
        assert_eq!(veil(bg, 0.0).a(), 0);
        assert_eq!(veil(bg, 1.0).a(), 255);
        assert_eq!(veil(bg, 2.0).a(), 255, "kept in range");
    }
}
