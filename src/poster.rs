//! Offscreen Retina annual summary poster renderer (`cpui::Offscreen` -> pure-Rust PNG).

use std::path::PathBuf;

use chrono::{Local, NaiveDate};
use cpui::{App, Context, IconName, Offscreen, Theme, Ui};

use crate::i18n::Language;
use crate::keys::short_display_name;
use crate::model::{HeatmapPalette, StatsStore, format_number};
use crate::png::encode_rgbx_u32_png;
use crate::ui_charts::{draw_labeled_bar_chart, draw_year_heatmap, heat_color};
use crate::ui_keyboard::draw_keyboard_heatmap;

struct PosterApp {
    store: StatsStore,
    year: i32,
    today: NaiveDate,
    palette: HeatmapPalette,
    lang: Language,
    daily_goal: u64,
}

impl App for PosterApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let lang = self.lang;
        let summary = self.store.year_summary(self.year, self.today);
        let year_agg = self.store.aggregate_year(self.year);
        let theme = ui.theme();
        let dark = theme.is_dark();

        ui.column()
            .fill()
            .p(28)
            .gap(16)
            .bg(theme.background)
            .children(|ui| {
                // Header
                ui.row().w_fill().items_center().gap(10).children(|ui| {
                    ui.icon(IconName::Keyboard)
                        .size(24)
                        .text_color(theme.accent);
                    ui.title(lang.year_report_title(self.year));
                    ui.spacer();
                    ui.badge(lang.app_name()).primary();
                    ui.badge("100% Local");
                });

                // 4 Annual KPIs
                ui.grid_cols(4)
                    .w_fill()
                    .gap(12)
                    .items_stretch()
                    .children(|ui| {
                        poster_kpi(
                            ui,
                            lang.year_kpi_total(),
                            format_number(summary.total),
                            Some(lang.unit_keys()),
                        );
                        poster_kpi(
                            ui,
                            lang.year_kpi_active_days(),
                            summary.active_days.to_string(),
                            Some(lang.unit_days()),
                        );
                        poster_kpi(
                            ui,
                            lang.year_kpi_daily_avg(),
                            format_number(summary.daily_avg),
                            Some(lang.unit_per_day()),
                        );
                        poster_kpi(
                            ui,
                            lang.year_kpi_active_time(),
                            lang.format_duration(summary.total_active_minutes),
                            None,
                        );
                    });

                // Annual Heatmap Card
                ui.card().w_fill().gap(8).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.icon(IconName::Calendar)
                            .size(16)
                            .text_color(theme.accent);
                        ui.heading(lang.heatmap_title(self.year));
                        ui.spacer();
                        let palette = self.palette;
                        ui.row().gap(4).items_center().children(|ui| {
                            ui.text(lang.legend_less()).text_sm().muted();
                            ui.canvas(72, 12).pointer_events_none().paint(|p| {
                                for lvl in 0..=4usize {
                                    let c = heat_color(lvl, palette, dark);
                                    p.rounded(
                                        cpui::Rect::new(lvl as f32 * 15.0, 0.0, 12.0, 12.0),
                                        2.5,
                                        c,
                                    );
                                }
                            });
                            ui.text(lang.legend_more()).text_sm().muted();
                        });
                    });

                    let scale_max = summary
                        .max_day_count
                        .max(self.daily_goal / 2)
                        .max(200);
                    let _ = draw_year_heatmap(
                        ui,
                        &self.store,
                        self.year,
                        self.today,
                        self.today,
                        self.palette,
                        scale_max,
                        lang,
                    );
                });

                // Full Keyboard Heatmap Card
                ui.card().w_fill().gap(8).children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.heading(lang.kbd_heatmap_title());
                        ui.spacer();
                        let top3: Vec<String> = year_agg
                            .top_keys(3)
                            .into_iter()
                            .map(|(k, v)| {
                                format!("{} ({})", short_display_name(k), format_number(v))
                            })
                            .collect();
                        if !top3.is_empty() {
                            ui.text(lang.kbd_most_pressed(&top3.join("  ·  ")))
                                .text_sm()
                                .muted();
                        }
                    });
                    let _ = draw_keyboard_heatmap(ui, &year_agg, self.palette);
                });

                // Bottom 2-column: Monthly Trend + Milestones & Top Shortcuts
                ui.grid_cols(2)
                    .w_fill()
                    .gap(12)
                    .items_stretch()
                    .children(|ui| {
                        ui.card().gap(8).children(|ui| {
                            ui.heading(lang.monthly_trend_title());
                            let months = lang.months();
                            let _ = draw_labeled_bar_chart(
                                ui,
                                &months,
                                &summary.monthly_totals,
                                156.0,
                                self.palette,
                            );
                            let top_sc: Vec<String> = year_agg
                                .top_shortcuts(4)
                                .into_iter()
                                .map(|(k, v)| format!("{k} ({})", format_number(v)))
                                .collect();
                            if !top_sc.is_empty() {
                                ui.text(format_args!("Top: {}", top_sc.join(" · ")))
                                    .text_sm()
                                    .muted()
                                    .truncate();
                            }
                        });

                        ui.card().gap(8).children(|ui| {
                            ui.heading(lang.milestones_title());
                            let peak_day_str = summary
                                .peak_day
                                .map(|(d, c)| {
                                    format!(
                                        "{} ({}) · {} {}",
                                        d.format("%Y-%m-%d"),
                                        lang.weekday_name(d),
                                        format_number(c),
                                        lang.unit_keys()
                                    )
                                })
                                .unwrap_or_else(|| "-".into());
                            let peak_hour_str = summary
                                .peak_hour
                                .map(|(h, c)| {
                                    format!(
                                        "{h:02}:00–{h:02}:59 ({} {})",
                                        format_number(c),
                                        lang.unit_keys()
                                    )
                                })
                                .unwrap_or_else(|| "-".into());

                            let labels = lang.milestone_labels();
                            let values = [
                                peak_day_str,
                                peak_hour_str,
                                format!("{} {}", summary.longest_streak, lang.unit_days()),
                                format!("{} {}", summary.peak_kpm, lang.unit_kpm()),
                                lang.format_distance(summary.total as f64 * 0.019),
                                lang.format_pages(summary.total as f64 / 2500.0),
                            ];
                            for (lbl, val) in labels.into_iter().zip(values) {
                                ui.row()
                                    .w_fill()
                                    .justify_between()
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(lbl).text_sm().muted();
                                        ui.text(val).text_sm().font_medium();
                                    });
                            }
                        });
                    });

                // Footer
                ui.row().w_fill().items_center().children(|ui| {
                    ui.text(format_args!(
                        "{} · {}",
                        lang.app_name(),
                        Local::now().format("%Y-%m-%d")
                    ))
                    .text_sm()
                    .muted();
                    ui.spacer();
                    ui.text("github.com/fensu/dazi").text_sm().muted();
                });
            });
    }
}

fn poster_kpi(ui: &mut Ui<'_>, label: &str, value: String, unit: Option<&str>) {
    ui.card().gap(4).children(|ui| {
        ui.text(label).text_sm().muted();
        ui.row().gap(6).items_baseline().children(|ui| {
            ui.text(value).text_size(22).font_bold();
            if let Some(u) = unit {
                ui.text(u).text_sm().muted();
            }
        });
    });
}

/// Renders a crisp 2x Retina (1840x2080) annual summary poster PNG and saves it to `dest`.
pub fn export_annual_poster_png(
    store: &StatsStore,
    year: i32,
    palette: HeatmapPalette,
    lang: Language,
    daily_goal: u64,
    theme: Theme,
    dest: PathBuf,
) -> Result<PathBuf, String> {
    let mut poster = PosterApp {
        store: StatsStore::new(store.years.clone()),
        year,
        today: Local::now().date_naive(),
        palette,
        lang,
        daily_goal,
    };

    let width = 920.0;
    let height = 1040.0;
    let scale = 2.0;

    let mut target = Offscreen::new(width, height, scale).map_err(|e| e.to_string())?;
    let mut ctx = Context::new(theme);
    ctx.set_locale(lang.cpui_locale());
    // Two frames: frame 1 computes layout rects, frame 2 paints all Canvas widgets at final size.
    ctx.frame(&mut target, &mut poster);
    ctx.frame(&mut target, &mut poster);

    let snap = target.snapshot();
    let png_bytes = encode_rgbx_u32_png(snap.width, snap.height, &snap.pixels);

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&dest, png_bytes).map_err(|e| e.to_string())?;
    Ok(dest)
}
