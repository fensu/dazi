//! Canvas-based charts: annual GitHub-style heatmap, 24-hour distribution,
//! 12-month trend, weekday distribution, and A-Z letter frequency chart.

use chrono::{Datelike, NaiveDate};
use cpui::{Color, CursorIcon, Font, Rect, Sizing, Ui};

use crate::i18n::Language;
use crate::keys::ALPHABET;
use crate::model::{AggregatedStats, HeatmapPalette, StatsStore, format_number};

/// Maps a count to an intensity level 0..=4 relative to a scale ceiling.
pub fn heat_level(count: u64, scale_max: u64) -> usize {
    if count == 0 {
        return 0;
    }
    let denom = scale_max.max(4) as f64;
    let ratio = (count as f64 / denom).clamp(0.0, 1.0);
    if ratio <= 0.22 {
        1
    } else if ratio <= 0.48 {
        2
    } else if ratio <= 0.76 {
        3
    } else {
        4
    }
}

pub fn heat_color(level: usize, palette: HeatmapPalette, dark: bool) -> Color {
    if level == 0 {
        return if dark {
            Color::hex(0x27272a)
        } else {
            Color::hex(0xebedf0)
        };
    }
    let colors = palette.levels(dark);
    Color::hex(colors[(level - 1).min(3)])
}

pub struct HeatmapInteraction {
    pub hovered: Option<NaiveDate>,
    pub clicked: Option<NaiveDate>,
}

/// Draws a full-year 53-week x 7-day GitHub-style calendar heatmap on a responsive Canvas.
pub fn draw_year_heatmap(
    ui: &mut Ui<'_>,
    store: &StatsStore,
    year: i32,
    today: NaiveDate,
    selected: NaiveDate,
    palette: HeatmapPalette,
    scale_max: u64,
    lang: Language,
) -> HeatmapInteraction {
    let Some(jan1) = NaiveDate::from_ymd_opt(year, 1, 1) else {
        return HeatmapInteraction {
            hovered: None,
            clicked: None,
        };
    };
    let Some(dec31) = NaiveDate::from_ymd_opt(year, 12, 31) else {
        return HeatmapInteraction {
            hovered: None,
            clicked: None,
        };
    };

    let start_offset = jan1.weekday().num_days_from_monday() as i32; // 0 = Mon .. 6 = Sun
    let total_days = (dec31 - jan1).num_days() as i32 + 1;
    let num_weeks = ((start_offset + total_days + 6) / 7) as usize;

    let pointer = ui.pointer();
    let mut hovered_date: Option<NaiveDate> = None;

    let resp = ui
        .canvas(Sizing::FILL, 146)
        .track_pointer()
        .aria_label("年度键盘敲击热力图")
        .paint(|p| {
            let (w, _h) = p.size();
            if w <= 10.0 {
                return;
            }
            let theme = *p.theme();
            let dark = theme.is_dark();
            let left_pad = 24.0;
            let top_pad = 20.0;
            let gap = 3.0;
            let usable_w = (w - left_pad - 4.0).max(100.0);
            let cell = ((usable_w - gap * (num_weeks.saturating_sub(1) as f32)) / num_weeks as f32)
                .clamp(7.0, 14.5);
            let step = cell + gap;
            let radius = (cell * 0.22).clamp(1.5, 3.0);

            let local_ptr = pointer
                .filter(|_| p.response().hovered())
                .map(|(px, py)| (px - p.response().rect().x, py - p.response().rect().y));

            let label_font = Font::ui(10.5);

            // Weekday labels on the left (Mon, Wed, Fri, Sun)
            for (row, label) in lang.heatmap_weekday_ticks() {
                let y = top_pad + row as f32 * step + (cell - 11.0) * 0.5;
                p.text(label_font, (2.0, y), label, theme.muted_foreground);
            }

            // Month labels across the top
            let months = lang.months();
            let mut last_month_x = -100.0f32;
            for month in 1..=12u32 {
                if let Some(first_of_month) = NaiveDate::from_ymd_opt(year, month, 1) {
                    let day_idx = (first_of_month - jan1).num_days() as i32;
                    let col = ((start_offset + day_idx) / 7) as usize;
                    let x = left_pad + col as f32 * step;
                    if x - last_month_x >= 28.0 {
                        p.text(
                            label_font,
                            (x, 2.0),
                            months[(month - 1) as usize],
                            theme.muted_foreground,
                        );
                        last_month_x = x;
                    }
                }
            }

            // Draw day cells
            let mut cur = jan1;
            let mut day_idx = 0i32;
            while cur <= dec31 {
                let grid_pos = start_offset + day_idx;
                let col = (grid_pos / 7) as usize;
                let row = (grid_pos % 7) as usize;
                let x = left_pad + col as f32 * step;
                let y = top_pad + row as f32 * step;
                let rect = Rect::new(x, y, cell, cell);

                let is_hovered = local_ptr.is_some_and(|(lx, ly)| {
                    lx >= x - 1.5 && lx <= x + cell + 1.5 && ly >= y - 1.5 && ly <= y + cell + 1.5
                });
                if is_hovered {
                    hovered_date = Some(cur);
                }

                let count = store.day_count(cur);
                let level = heat_level(count, scale_max);
                let mut fill = heat_color(level, palette, dark);

                // Slightly dim future dates
                if cur > today && count == 0 {
                    fill = fill.alpha(0.45);
                }

                p.rounded(rect, radius, fill);

                // Selection ring or hover outline
                if cur == selected {
                    let ring_color = theme.foreground;
                    stroke_rect_outline(p, rect, 1.6, ring_color);
                } else if is_hovered {
                    stroke_rect_outline(p, rect, 1.2, theme.foreground.alpha(0.65));
                } else if cur == today {
                    // Subtle accent corner mark for today
                    stroke_rect_outline(p, rect, 1.1, theme.accent);
                }

                let Some(next) = cur.succ_opt() else {
                    break;
                };
                cur = next;
                day_idx += 1;
            }
        });

    if hovered_date.is_some() {
        ui.set_cursor(CursorIcon::Pointer);
    }

    let clicked = if resp.clicked() { hovered_date } else { None };
    HeatmapInteraction {
        hovered: hovered_date,
        clicked,
    }
}

/// Draws a 24-hour vertical bar chart with gridlines, hover readout, and optional current-hour accent.
pub fn draw_hourly_chart(
    ui: &mut Ui<'_>,
    hourly: &[u64; 24],
    highlight_hour: Option<usize>,
    palette: HeatmapPalette,
) -> Option<usize> {
    let pointer = ui.pointer();
    let mut hovered_hour: Option<usize> = None;

    let max_val = hourly.iter().copied().max().unwrap_or(0);
    let y_max = nice_ceiling(max_val.max(10));

    let _resp = ui
        .canvas(Sizing::FILL, 172)
        .track_pointer()
        .aria_label("24小时敲击分布图")
        .paint(|p| {
            let (w, h) = p.size();
            if w <= 20.0 || h <= 20.0 {
                return;
            }
            let theme = *p.theme();
            let dark = theme.is_dark();
            let left_pad = 42.0;
            let right_pad = 8.0;
            let top_pad = 16.0;
            let bottom_pad = 22.0;
            let chart_w = (w - left_pad - right_pad).max(60.0);
            let chart_h = (h - top_pad - bottom_pad).max(40.0);
            let baseline = top_pad + chart_h;

            let local_ptr = pointer
                .filter(|_| p.response().hovered())
                .map(|(px, py)| (px - p.response().rect().x, py - p.response().rect().y));

            let axis_font = Font::mono(10.5);

            // Horizontal dashed-like subtle gridlines at 0%, 50%, 100%
            for (frac, val) in [(0.0f32, 0u64), (0.5, y_max / 2), (1.0, y_max)] {
                let y = baseline - frac * chart_h;
                p.line(
                    (left_pad, y),
                    (left_pad + chart_w, y),
                    1.0,
                    theme.border.alpha(if frac == 0.0 { 0.9 } else { 0.55 }),
                );
                let label = compact_count(val);
                let tw = p.measure(axis_font, &label);
                p.text(
                    axis_font,
                    ((left_pad - tw - 6.0).max(0.0), y - 6.0),
                    &label,
                    theme.muted_foreground,
                );
            }

            let slot_w = chart_w / 24.0;
            let bar_w = (slot_w * 0.66).clamp(4.0, 26.0);
            let levels = palette.levels(dark);
            let accent = Color::hex(palette.accent_hex());

            for (hour, &count) in hourly.iter().enumerate() {
                let slot_x = left_pad + hour as f32 * slot_w;
                let bar_x = slot_x + (slot_w - bar_w) * 0.5;

                let is_hovered = local_ptr.is_some_and(|(lx, ly)| {
                    lx >= slot_x && lx < slot_x + slot_w && ly >= top_pad && ly <= baseline + 16.0
                });
                if is_hovered {
                    hovered_hour = Some(hour);
                }

                // Subtle column highlight on hover
                if is_hovered {
                    p.rounded(
                        Rect::new(slot_x + 1.0, top_pad, slot_w - 2.0, chart_h),
                        4.0,
                        theme.muted.alpha(0.75),
                    );
                }

                if count > 0 {
                    let frac = (count as f32 / y_max as f32).clamp(0.0, 1.0);
                    let bh = (frac * chart_h).max(3.0);
                    let bar_y = baseline - bh;
                    let base_color = if highlight_hour == Some(hour) {
                        accent
                    } else {
                        let lvl = heat_level(count, max_val.max(4));
                        Color::hex(levels[(lvl.saturating_sub(1)).min(3)])
                    };
                    let color = if is_hovered {
                        accent
                    } else {
                        base_color
                    };
                    p.rounded(
                        Rect::new(bar_x, bar_y, bar_w, bh),
                        [3.5, 3.5, 0.0, 0.0],
                        color,
                    );

                    if is_hovered {
                        let val_str = format_number(count);
                        let tw = p.measure(axis_font, &val_str);
                        let tx = (slot_x + slot_w * 0.5 - tw * 0.5)
                            .clamp(left_pad, left_pad + chart_w - tw);
                        p.text(
                            axis_font,
                            (tx, (bar_y - 14.0).max(0.0)),
                            &val_str,
                            theme.foreground,
                        );
                    }
                } else {
                    // Subtle zero stub
                    p.rounded(
                        Rect::new(bar_x, baseline - 2.0, bar_w, 2.0),
                        1.0,
                        theme.border.alpha(0.6),
                    );
                }

                // X-axis tick labels every 3 hours + 23
                if hour % 3 == 0 || hour == 23 {
                    let label = format!("{hour:02}");
                    let tw = p.measure(axis_font, &label);
                    let tx = slot_x + (slot_w - tw) * 0.5;
                    let label_color = if highlight_hour == Some(hour) || is_hovered {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    };
                    p.text(axis_font, (tx, baseline + 5.0), &label, label_color);
                }
            }
        });

    hovered_hour
}

/// Draws a generic labeled vertical bar chart (used for 12-month trend and 7-day weekday stats).
pub fn draw_labeled_bar_chart(
    ui: &mut Ui<'_>,
    labels: &[&str],
    values: &[u64],
    height: f32,
    palette: HeatmapPalette,
) -> Option<usize> {
    let pointer = ui.pointer();
    let mut hovered: Option<usize> = None;
    let max_val = values.iter().copied().max().unwrap_or(0);
    let y_max = nice_ceiling(max_val.max(10));
    let n = labels.len().min(values.len()).max(1);

    let _ = ui
        .canvas(Sizing::FILL, height)
        .track_pointer()
        .paint(|p| {
            let (w, h) = p.size();
            if w <= 20.0 || h <= 20.0 {
                return;
            }
            let theme = *p.theme();
            let dark = theme.is_dark();
            let left_pad = 42.0;
            let right_pad = 8.0;
            let top_pad = 16.0;
            let bottom_pad = 22.0;
            let chart_w = (w - left_pad - right_pad).max(60.0);
            let chart_h = (h - top_pad - bottom_pad).max(36.0);
            let baseline = top_pad + chart_h;

            let local_ptr = pointer
                .filter(|_| p.response().hovered())
                .map(|(px, py)| (px - p.response().rect().x, py - p.response().rect().y));

            let font = Font::ui(10.5);
            let mono = Font::mono(10.5);

            for (frac, val) in [(0.0f32, 0u64), (0.5, y_max / 2), (1.0, y_max)] {
                let y = baseline - frac * chart_h;
                p.line(
                    (left_pad, y),
                    (left_pad + chart_w, y),
                    1.0,
                    theme.border.alpha(if frac == 0.0 { 0.9 } else { 0.5 }),
                );
                let lbl = compact_count(val);
                let tw = p.measure(mono, &lbl);
                p.text(
                    mono,
                    ((left_pad - tw - 6.0).max(0.0), y - 6.0),
                    &lbl,
                    theme.muted_foreground,
                );
            }

            let slot_w = chart_w / n as f32;
            let bar_w = (slot_w * 0.56).clamp(8.0, 34.0);
            let levels = palette.levels(dark);
            let accent = Color::hex(palette.accent_hex());

            for i in 0..n {
                let val = values[i];
                let slot_x = left_pad + i as f32 * slot_w;
                let bar_x = slot_x + (slot_w - bar_w) * 0.5;
                let is_hovered = local_ptr.is_some_and(|(lx, ly)| {
                    lx >= slot_x && lx < slot_x + slot_w && ly >= top_pad && ly <= baseline + 16.0
                });
                if is_hovered {
                    hovered = Some(i);
                    p.rounded(
                        Rect::new(slot_x + 2.0, top_pad, slot_w - 4.0, chart_h),
                        4.0,
                        theme.muted.alpha(0.7),
                    );
                }

                if val > 0 {
                    let frac = (val as f32 / y_max as f32).clamp(0.0, 1.0);
                    let bh = (frac * chart_h).max(3.0);
                    let bar_y = baseline - bh;
                    let lvl = heat_level(val, max_val.max(4));
                    let color = if is_hovered {
                        accent
                    } else {
                        Color::hex(levels[(lvl.saturating_sub(1)).min(3)])
                    };
                    p.rounded(
                        Rect::new(bar_x, bar_y, bar_w, bh),
                        [4.0, 4.0, 0.0, 0.0],
                        color,
                    );

                    if is_hovered {
                        let txt = format_number(val);
                        let tw = p.measure(mono, &txt);
                        let tx = (slot_x + slot_w * 0.5 - tw * 0.5)
                            .clamp(left_pad, left_pad + chart_w - tw);
                        p.text(mono, (tx, (bar_y - 14.0).max(0.0)), &txt, theme.foreground);
                    }
                } else {
                    p.rounded(
                        Rect::new(bar_x, baseline - 2.0, bar_w, 2.0),
                        1.0,
                        theme.border.alpha(0.6),
                    );
                }

                let tw = p.measure(font, labels[i]);
                let tx = slot_x + (slot_w - tw) * 0.5;
                p.text(
                    font,
                    (tx, baseline + 5.0),
                    labels[i],
                    if is_hovered {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    },
                );
            }
        });

    hovered
}

/// Draws the 26-letter (A-Z) frequency chart, optionally sorted by count descending.
pub fn draw_alphabet_chart(
    ui: &mut Ui<'_>,
    stats: &AggregatedStats,
    sort_by_freq: bool,
    palette: HeatmapPalette,
) -> Option<(&'static str, u64)> {
    let mut entries: Vec<(&'static str, u64)> = ALPHABET
        .iter()
        .map(|&letter| (letter, stats.keys.get(letter).copied().unwrap_or(0)))
        .collect();
    if sort_by_freq {
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    }

    let pointer = ui.pointer();
    let mut hovered: Option<(&'static str, u64)> = None;
    let max_val = entries.iter().map(|&(_, v)| v).max().unwrap_or(0);
    let y_max = nice_ceiling(max_val.max(5));

    let _ = ui
        .canvas(Sizing::FILL, 148)
        .track_pointer()
        .aria_label("A-Z 字母统计")
        .paint(|p| {
            let (w, h) = p.size();
            if w <= 20.0 || h <= 20.0 {
                return;
            }
            let theme = *p.theme();
            let dark = theme.is_dark();
            let left_pad = 36.0;
            let right_pad = 6.0;
            let top_pad = 16.0;
            let bottom_pad = 20.0;
            let chart_w = (w - left_pad - right_pad).max(80.0);
            let chart_h = (h - top_pad - bottom_pad).max(36.0);
            let baseline = top_pad + chart_h;

            let local_ptr = pointer
                .filter(|_| p.response().hovered())
                .map(|(px, py)| (px - p.response().rect().x, py - p.response().rect().y));

            let mono = Font::mono(10.5);
            for (frac, val) in [(0.0f32, 0u64), (1.0, y_max)] {
                let y = baseline - frac * chart_h;
                p.line(
                    (left_pad, y),
                    (left_pad + chart_w, y),
                    1.0,
                    theme.border.alpha(if frac == 0.0 { 0.9 } else { 0.45 }),
                );
                let lbl = compact_count(val);
                let tw = p.measure(mono, &lbl);
                p.text(
                    mono,
                    ((left_pad - tw - 5.0).max(0.0), y - 6.0),
                    &lbl,
                    theme.muted_foreground,
                );
            }

            let slot_w = chart_w / 26.0;
            let bar_w = (slot_w * 0.66).clamp(4.0, 22.0);
            let levels = palette.levels(dark);
            let accent = Color::hex(palette.accent_hex());

            for (i, &(letter, count)) in entries.iter().enumerate() {
                let slot_x = left_pad + i as f32 * slot_w;
                let bar_x = slot_x + (slot_w - bar_w) * 0.5;
                let is_hovered = local_ptr.is_some_and(|(lx, ly)| {
                    lx >= slot_x && lx < slot_x + slot_w && ly >= top_pad && ly <= baseline + 16.0
                });
                if is_hovered {
                    hovered = Some((letter, count));
                    p.rounded(
                        Rect::new(slot_x + 1.0, top_pad, slot_w - 2.0, chart_h),
                        3.0,
                        theme.muted.alpha(0.75),
                    );
                }

                if count > 0 {
                    let frac = (count as f32 / y_max as f32).clamp(0.0, 1.0);
                    let bh = (frac * chart_h).max(3.0);
                    let bar_y = baseline - bh;
                    let lvl = heat_level(count, max_val.max(4));
                    let color = if is_hovered {
                        accent
                    } else {
                        Color::hex(levels[(lvl.saturating_sub(1)).min(3)])
                    };
                    p.rounded(
                        Rect::new(bar_x, bar_y, bar_w, bh),
                        [3.0, 3.0, 0.0, 0.0],
                        color,
                    );
                    if is_hovered {
                        let txt = format_number(count);
                        let tw = p.measure(mono, &txt);
                        let tx = (slot_x + slot_w * 0.5 - tw * 0.5)
                            .clamp(left_pad, left_pad + chart_w - tw);
                        p.text(mono, (tx, (bar_y - 14.0).max(0.0)), &txt, theme.foreground);
                    }
                } else {
                    p.rounded(
                        Rect::new(bar_x, baseline - 2.0, bar_w, 2.0),
                        1.0,
                        theme.border.alpha(0.55),
                    );
                }

                let tw = p.measure(mono, letter);
                let tx = slot_x + (slot_w - tw) * 0.5;
                p.text(
                    mono,
                    (tx, baseline + 4.0),
                    letter,
                    if is_hovered {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    },
                );
            }
        });

    hovered
}

fn stroke_rect_outline(p: &mut cpui::Painter<'_>, r: Rect, width: f32, color: Color) {
    let x0 = r.x;
    let y0 = r.y;
    let x1 = r.x + r.w;
    let y1 = r.y + r.h;
    p.line((x0, y0), (x1, y0), width, color);
    p.line((x1, y0), (x1, y1), width, color);
    p.line((x1, y1), (x0, y1), width, color);
    p.line((x0, y1), (x0, y0), width, color);
}

fn nice_ceiling(v: u64) -> u64 {
    if v <= 10 {
        return 10;
    }
    let mag = 10u64.pow((v as f64).log10().floor() as u32);
    let norm = (v as f64) / (mag as f64);
    let step = if norm <= 1.2 {
        1.2
    } else if norm <= 1.5 {
        1.5
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 3.0 {
        3.0
    } else if norm <= 5.0 {
        5.0
    } else if norm <= 8.0 {
        8.0
    } else {
        10.0
    };
    ((step * mag as f64).ceil() as u64).max(v)
}

pub fn compact_count(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.1}M", v as f64 / 1_000_000.0)
    } else if v >= 10_000 {
        format!("{:.1}w", v as f64 / 10_000.0)
    } else if v >= 1_000 {
        format!("{:.1}k", v as f64 / 1_000.0)
    } else {
        v.to_string()
    }
}
