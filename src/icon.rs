//! Generates crisp anti-aliased RGBA keycap icons at any resolution for window, tray,
//! Windows `.ico`, and macOS `.icns`.

use cpui::Bitmap;

/// Renders a scalable rounded keycap icon with 4 heatmap tiles into RGBA8 pixels.
pub fn render_icon_rgba(size: usize, accent_hex: u32, paused: bool) -> Vec<u8> {
    let mut pixels = vec![0u8; size * size * 4];
    let s = size as f32;
    let scale = s / 32.0;

    let ar = ((accent_hex >> 16) & 0xff) as f32;
    let ag = ((accent_hex >> 8) & 0xff) as f32;
    let ab = (accent_hex & 0xff) as f32;

    let (bg_r, bg_g, bg_b) = if paused {
        (113.0, 113.0, 122.0)
    } else {
        (ar, ag, ab)
    };

    let aa = 0.85 * scale.sqrt().max(0.8);

    for y in 0..size {
        for x in 0..size {
            // Map pixel center into canonical 0..32 design space
            let fx = (x as f32 + 0.5) / scale;
            let fy = (y as f32 + 0.5) / scale;

            let d = rounded_box_sdf(fx - 16.0, fy - 16.0, 13.8, 13.8, 6.8) * scale;
            let alpha = (0.5 - d / aa + 0.5).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }

            // Subtle top-to-bottom keycap bevel gradient
            let shade = 1.10 - (fy / 32.0) * 0.24;
            let mut r = (bg_r * shade).clamp(0.0, 255.0);
            let mut g = (bg_g * shade).clamp(0.0, 255.0);
            let mut b = (bg_b * shade).clamp(0.0, 255.0);

            // Inner 2x2 GitHub-style heatmap tiles
            let tiles = [
                (11.0, 11.0, 0.45),
                (21.0, 11.0, 0.88),
                (11.0, 21.0, 0.78),
                (21.0, 21.0, 1.00),
            ];
            for (tx, ty, op) in tiles {
                let td = rounded_box_sdf(fx - tx, fy - ty, 3.35, 3.35, 1.35) * scale;
                let ta = (0.5 - td / aa + 0.5).clamp(0.0, 1.0) * op;
                if ta > 0.0 {
                    r = r * (1.0 - ta) + 255.0 * ta;
                    g = g * (1.0 - ta) + 255.0 * ta;
                    b = b * (1.0 - ta) + 255.0 * ta;
                }
            }

            let idx = (y * size + x) * 4;
            pixels[idx] = r.round() as u8;
            pixels[idx + 1] = g.round() as u8;
            pixels[idx + 2] = b.round() as u8;
            pixels[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }

    pixels
}

/// Returns a 32x32 CPUI `Bitmap` for the window titlebar and system tray.
pub fn app_icon(accent_hex: u32, paused: bool) -> Bitmap {
    let pixels = render_icon_rgba(32, accent_hex, paused);
    Bitmap::from_rgba(32, 32, pixels).expect("32x32 icon bitmap")
}

fn rounded_box_sdf(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let outside = (qx.max(0.0).hypot(qy.max(0.0))) - r;
    let inside = qx.max(qy).min(0.0);
    outside + inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::png::{encode_rgba_png, pack_icns, pack_ico};

    #[test]
    fn generate_app_icon_assets_if_requested() {
        let Ok(out_dir) = std::env::var("DAZI_GEN_ICONS") else {
            return;
        };
        let dir = std::path::PathBuf::from(out_dir);
        std::fs::create_dir_all(&dir).unwrap();

        let accent = 0x16a34a;
        let ico_frames: Vec<(u32, Vec<u8>)> = [16u32, 32, 48, 256]
            .into_iter()
            .map(|sz| {
                let rgba = render_icon_rgba(sz as usize, accent, false);
                (sz, encode_rgba_png(sz, sz, &rgba))
            })
            .collect();
        std::fs::write(dir.join("dazi.ico"), pack_ico(&ico_frames)).unwrap();

        let icns_frames: Vec<(&[u8; 4], Vec<u8>)> = [
            (b"ic07", 128u32),
            (b"ic08", 256u32),
            (b"ic09", 512u32),
        ]
        .into_iter()
        .map(|(tag, sz)| {
            let rgba = render_icon_rgba(sz as usize, accent, false);
            (tag, encode_rgba_png(sz, sz, &rgba))
        })
        .collect();
        std::fs::write(dir.join("dazi.icns"), pack_icns(&icns_frames)).unwrap();
    }
}
