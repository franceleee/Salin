//! [Claude] 1.0.15 (Franz): Salin's icon, his green, yellow and orange sound
//! bars. icons/salin.png (256 px) is the window, taskbar and tray picture;
//! icons/salin.ico (16 to 256 px) is built into salin.exe by build.rs, so
//! Explorer, the desktop and Start menu shortcuts and taskbar pins show it.

use std::sync::OnceLock;

use eframe::egui;

use image::{ImageBuffer, Rgba, RgbaImage, imageops::FilterType};

const PNG: &[u8] = include_bytes!("../icons/salin.png");

fn picture() -> Result<&'static RgbaImage, String> {
    static PICTURE: OnceLock<Result<RgbaImage, String>> = OnceLock::new();
    PICTURE
        .get_or_init(|| image::load_from_memory(PNG).map(|img| img.into_rgba8()).map_err(|e| format!("Salin's icon could not be read: {e}")))
        .as_ref()
        .map_err(Clone::clone)
}

/// The window and taskbar icon.
pub fn window_icon() -> Result<egui::IconData, String> {
    let img = picture()?;
    Ok(egui::IconData { rgba: img.as_raw().clone(), width: img.width(), height: img.height() })
}

/// The tray icon at size × size: in colour while live translation is on, grey
/// while it is off. RGBA, straight alpha.
pub fn pixels(size: u32, lit: bool) -> Result<Vec<u8>, String> {
    let img = picture()?;
    // Shrunk with premultiplied alpha, so the bars' edges don't darken.
    let premultiplied: ImageBuffer<Rgba<f32>, Vec<f32>> = ImageBuffer::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0.map(|c| c as f32 / 255.0);
        Rgba([r * a, g * a, b * a, a])
    });
    let small = image::imageops::resize(&premultiplied, size, size, FilterType::Triangle);
    // At tray sizes a bar is thinner than a pixel and comes out see-through;
    // Franz (1.0.15): make the strongest pixel solid so the bars look crisp.
    let strongest = small.pixels().map(|p| p.0[3]).fold(0.0_f32, f32::max);
    let boost = if strongest > 0.0 { 1.0 / strongest } else { 1.0 };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for pixel in small.pixels() {
        let [r, g, b, a] = pixel.0;
        let shown = (a * boost).min(1.0);
        let mut rgb = if a > 0.0 { [r / a, g / a, b / a] } else { [0.0; 3] };
        if !lit {
            let grey = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
            rgb = [grey * 0.55 + 0.2; 3];
        }
        for c in rgb {
            out.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        out.push((shown.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_icon_is_salins_and_loads() {
        let icon = window_icon().expect("icons/salin.png must decode");
        assert_eq!((icon.width, icon.height), (256, 256));
    }

    #[test]
    fn tray_icon_is_grey_when_off_and_coloured_when_on() {
        for size in [16, 20, 24, 32, 64] {
            let on = pixels(size, true).unwrap();
            let off = pixels(size, false).unwrap();
            assert_eq!(on.len(), (size * size * 4) as usize);
            // Corners see-through (the bars have a margin round them).
            assert_eq!(on[3], 0);
            let strongest = on.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
            assert!(strongest == 255, "some bar is solid at {size} px (strongest {strongest})");
            // On: some pixel clearly coloured. Off: every pixel grey.
            assert!(on.chunks_exact(4).any(|p| p[3] > 128 && p[0].abs_diff(p[2]) > 100));
            assert!(off.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2]));
            assert_eq!(on.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>(), off.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>());
        }
    }
}
