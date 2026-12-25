//! Generates crisp 32x32 RGBA keycap icon bitmaps for the window and system tray.

use cpui::Bitmap;

/// Draws a minimalist rounded keycap icon with 4 heatmap dots inside.
pub fn app_icon(accent_hex: u32, paused: bool) -> Bitmap {
    const SIZE: usize = 32;
    let mut pixels = vec![0u8; SIZE * SIZE * 4];

    let ar = ((accent_hex >> 16) & 0xff) as f32;
    let ag = ((accent_hex >> 8) & 0xff) as f32;
    let ab = (accent_hex & 0xff) as f32;

    let (bg_r, bg_g, bg_b) = if paused {
        (113.0, 113.0, 122.0) // muted zinc when paused
    } else {
        (ar, ag, ab)
    };

    // Outer rounded square (2..30, radius 7)
    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let d = rounded_box_sdf(fx - 16.0, fy - 16.0, 13.5, 13.5, 6.5);
            let alpha = (0.8 - d).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }

            // Subtle vertical bevel gradient
            let shade = 1.08 - (fy / SIZE as f32) * 0.22;
            let mut r = (bg_r * shade).clamp(0.0, 255.0);
            let mut g = (bg_g * shade).clamp(0.0, 255.0);
            let mut b = (bg_b * shade).clamp(0.0, 255.0);

            // Inner 2x2 heatmap tile grid (white squares of varying opacity)
            let tiles = [
                (11.0, 11.0, 0.55),
                (21.0, 11.0, 0.92),
                (11.0, 21.0, 0.85),
                (21.0, 21.0, 1.0),
            ];
            for (tx, ty, op) in tiles {
                let td = rounded_box_sdf(fx - tx, fy - ty, 3.3, 3.3, 1.3);
                let ta = (0.7 - td).clamp(0.0, 1.0) * op;
                if ta > 0.0 {
                    r = r * (1.0 - ta) + 255.0 * ta;
                    g = g * (1.0 - ta) + 255.0 * ta;
                    b = b * (1.0 - ta) + 255.0 * ta;
                }
            }

            let idx = (y * SIZE + x) * 4;
            pixels[idx] = r.round() as u8;
            pixels[idx + 1] = g.round() as u8;
            pixels[idx + 2] = b.round() as u8;
            pixels[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }

    Bitmap::from_rgba(SIZE as u32, SIZE as u32, pixels).expect("32x32 icon bitmap")
}

fn rounded_box_sdf(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let outside = (qx.max(0.0).hypot(qy.max(0.0))) - r;
    let inside = qx.max(qy).min(0.0);
    outside + inside
}
