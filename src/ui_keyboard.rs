//! Interactive full ANSI keyboard heatmap rendered on CPUI Canvas.

use cpui::{Color, CursorIcon, Font, Rect, Sizing, Ui};

use crate::keys::KEYBOARD_ROWS;
use crate::model::{AggregatedStats, HeatmapPalette};
use crate::ui_charts::compact_count;

pub struct HoveredKey {
    pub id: &'static str,
    pub count: u64,
}

/// Renders a proportional 75% ANSI keyboard where every keycap is heat-colored by its count.
pub fn draw_keyboard_heatmap(
    ui: &mut Ui<'_>,
    stats: &AggregatedStats,
    palette: HeatmapPalette,
) -> Option<HoveredKey> {
    let pointer = ui.pointer();
    let mut hovered: Option<HoveredKey> = None;

    // Max single-key count on the board for log-normalized heat coloring.
    let max_count = KEYBOARD_ROWS
        .iter()
        .flat_map(|row| row.iter())
        .map(|k| stats.keys.get(k.id).copied().unwrap_or(0))
        .max()
        .unwrap_or(0);

    let _ = ui
        .canvas(Sizing::FILL, 276)
        .track_pointer()
        .aria_label("全键盘热力图")
        .paint(|p| {
            let (w, h) = p.size();
            if w <= 40.0 || h <= 40.0 {
                return;
            }
            let theme = *p.theme();
            let dark = theme.is_dark();

            // Outer keyboard chassis background
            p.rounded(
                Rect::new(0.0, 0.0, w, h),
                10.0,
                if dark {
                    Color::hex(0x141417)
                } else {
                    Color::hex(0xf4f4f5)
                },
            );

            let pad_x = 12.0;
            let pad_y = 12.0;
            let gap = 4.5;
            let rows = KEYBOARD_ROWS.len();
            let row_h = ((h - pad_y * 2.0 - gap * (rows as f32 - 1.0)) / rows as f32).clamp(26.0, 44.0);
            let inner_w = (w - pad_x * 2.0).max(120.0);

            let local_ptr = pointer
                .filter(|_| p.response().hovered())
                .map(|(px, py)| (px - p.response().rect().x, py - p.response().rect().y));

            let levels = palette.levels(dark);
            let key_font = Font::ui(11.5).bold();
            let sub_font = Font::mono(9.5);

            for (row_idx, row) in KEYBOARD_ROWS.iter().enumerate() {
                let y = pad_y + row_idx as f32 * (row_h + gap);
                let total_units: f32 = row.iter().map(|k| k.width).sum();
                let total_gaps = gap * (row.len().saturating_sub(1) as f32);
                let unit_w = (inner_w - total_gaps) / total_units;

                let mut x = pad_x;
                for cap in *row {
                    let kw = cap.width * unit_w;
                    let rect = Rect::new(x, y, kw, row_h);

                    let count = stats.keys.get(cap.id).copied().unwrap_or(0);
                    let is_hovered = local_ptr.is_some_and(|(lx, ly)| {
                        lx >= x && lx <= x + kw && ly >= y && ly <= y + row_h
                    });
                    if is_hovered {
                        hovered = Some(HoveredKey { id: cap.id, count });
                    }

                    // Log-scaled heat intensity so Space/Enter don't wash out A-Z
                    let intensity = if count == 0 || max_count == 0 {
                        0.0
                    } else {
                        ((1.0 + count as f64).ln() / (1.0 + max_count as f64).ln()) as f32
                    };

                    let (fill, text_color, sub_color) =
                        keycap_colors(intensity, &levels, dark, &theme);

                    // Subtle bottom keycap shadow/ledge
                    p.rounded(
                        Rect::new(x, y + 1.5, kw, row_h),
                        5.5,
                        if dark {
                            Color::hex(0x000000).alpha(0.45)
                        } else {
                            Color::hex(0x000000).alpha(0.10)
                        },
                    );

                    // Main keycap surface
                    p.rounded(rect, 5.5, fill);

                    // Hover highlight outline
                    if is_hovered {
                        let ring = theme.foreground;
                        p.line((x, y), (x + kw, y), 1.6, ring);
                        p.line((x + kw, y), (x + kw, y + row_h), 1.6, ring);
                        p.line((x + kw, y + row_h), (x, y + row_h), 1.6, ring);
                        p.line((x, y + row_h), (x, y), 1.6, ring);
                    }

                    // Primary label
                    let lw = p.measure(key_font, cap.label);
                    let lx = x + (kw - lw) * 0.5;
                    if count > 0 && row_h >= 34.0 && kw >= 30.0 {
                        let ly = y + 5.0;
                        p.text(key_font, (lx, ly), cap.label, text_color);

                        let cnt = compact_count(count);
                        let cw = p.measure(sub_font, &cnt);
                        if cw <= kw - 4.0 {
                            p.text(
                                sub_font,
                                (x + (kw - cw) * 0.5, y + row_h - 14.5),
                                &cnt,
                                sub_color,
                            );
                        }
                    } else {
                        let ly = y + (row_h - 13.0) * 0.5;
                        p.text(key_font, (lx, ly), cap.label, text_color);
                    }

                    x += kw + gap;
                }
            }
        });

    if hovered.is_some() {
        ui.set_cursor(CursorIcon::Pointer);
    }

    hovered
}

fn keycap_colors(
    intensity: f32,
    levels: &[u32; 4],
    dark: bool,
    theme: &cpui::Theme,
) -> (Color, Color, Color) {
    if intensity <= 0.001 {
        let base = if dark {
            Color::hex(0x232328)
        } else {
            Color::hex(0xffffff)
        };
        return (base, theme.muted_foreground, theme.muted_foreground.alpha(0.7));
    }

    let c0 = Color::hex(levels[0]);
    let c1 = Color::hex(levels[1]);
    let c2 = Color::hex(levels[2]);
    let c3 = Color::hex(levels[3]);

    let fill = if intensity < 0.33 {
        c0.mix(c1, intensity / 0.33)
    } else if intensity < 0.66 {
        c1.mix(c2, (intensity - 0.33) / 0.33)
    } else {
        c2.mix(c3, ((intensity - 0.66) / 0.34).clamp(0.0, 1.0))
    };

    // Perceived luminance for readable label contrast
    let luma = 0.299 * fill.r + 0.587 * fill.g + 0.114 * fill.b;
    let text = if luma > 0.58 {
        Color::hex(0x111827)
    } else {
        Color::hex(0xffffff)
    };
    let sub = text.alpha(0.8);
    (fill, text, sub)
}
