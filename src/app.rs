//! Main CPUI application: tray & single-instance lifecycle, live recording, i18n, and 5-tab UI.

use std::fmt::Display;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate, Timelike};
use cpui::{
    App, AppControl, Appearance, Color, FileDialog, IconName, Options, Shortcut, Theme, Tone, Ui,
    Window,
};
use cpui_desktop::{
    Event as ShortcutEvent, GlobalShortcuts, SingleInstance, Tray, TrayEvent, TrayItem, TrayMenu,
};
use cpui_notify::{Notification, Notifications};

use crate::autostart;
use crate::hook::HookHandle;
use crate::i18n::Language;
use crate::icon::app_icon;
use crate::keys::{KeyCategory, short_display_name};
use crate::model::{
    AggregatedStats, AppSettings, StatsStore, ThemeMode, format_minute_of_day, format_number,
    is_app_ignored, parse_ignored_apps_csv, sanitize_device_id,
};
use crate::poster::export_annual_poster_png;
use crate::storage::Storage;
use crate::ui_charts::{
    draw_alphabet_chart, draw_hourly_chart, draw_labeled_bar_chart, draw_year_heatmap, heat_color,
};
use crate::ui_keyboard::draw_keyboard_heatmap;
use crate::updater::{
    CURRENT_VERSION, RELEASES_URL, REPO_URL, ReleaseInfo, UpdateOutcome, open_url, reveal_path,
    spawn_check_update, spawn_download_asset,
};

const APP_ID: &str = "io.dazi.keytracker";
const GLOBAL_HOTKEY: &str = "ctrl-alt-k";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Keyboard,
    Shortcuts,
    Year,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScopeRange {
    SelectedDay,
    Last7Days,
    WholeYear,
}

#[derive(Debug, Clone)]
enum UpdateUiState {
    Idle,
    Checking,
    UpToDate(String),
    Available(ReleaseInfo),
    Downloading(ReleaseInfo),
    Downloaded(PathBuf),
    Error(String),
}

pub struct DaziApp {
    storage: Storage,
    store: StatsStore,
    settings: AppSettings,
    hook: HookHandle,
    instance: Option<SingleInstance>,
    tray: Option<Tray>,
    shortcuts: Option<GlobalShortcuts>,
    notifications: Option<Notifications>,
    initialized: bool,
    start_silent: bool,
    tray_available: bool,

    // UI State
    tab: Tab,
    scope: ScopeRange,
    selected_year: i32,
    selected_date: NaiveDate,
    last_known_today: NaiveDate,
    sort_alphabet_by_freq: bool,
    autostart_enabled: bool,
    ignored_apps_input: String,
    device_id_input: String,
    status_notice: Option<(String, Instant)>,
    last_poster_path: Option<PathBuf>,
    update_state: UpdateUiState,
    update_rx: Option<Receiver<UpdateOutcome>>,

    // Continuous typing session tracker for optional wrist-rest reminders
    session_start: Option<Instant>,
    last_key_at: Option<Instant>,

    // Maintenance timestamps
    last_flush: Instant,
    last_tray_total: u64,
    last_tray_paused: bool,
    last_tray_update: Instant,
    pending_retheme: bool,
    pending_relocale: bool,
    pending_quit_from_close: bool,
}

impl DaziApp {
    pub fn new(
        storage: Storage,
        store: StatsStore,
        settings: AppSettings,
        hook: HookHandle,
        instance: Option<SingleInstance>,
        start_silent: bool,
    ) -> Self {
        let today = Local::now().date_naive();
        let today_total = store.day_count(today);
        let ignored_apps_input = settings.ignored_apps.join(", ");
        let device_id_input = settings.device_id.clone();
        Self {
            storage,
            store,
            settings,
            hook,
            instance,
            tray: None,
            shortcuts: None,
            notifications: None,
            initialized: false,
            start_silent,
            tray_available: false,
            tab: Tab::Overview,
            scope: ScopeRange::SelectedDay,
            selected_year: today.year(),
            selected_date: today,
            last_known_today: today,
            sort_alphabet_by_freq: false,
            autostart_enabled: autostart::is_enabled(),
            ignored_apps_input,
            device_id_input,
            status_notice: None,
            last_poster_path: None,
            update_state: UpdateUiState::Idle,
            update_rx: None,
            session_start: None,
            last_key_at: None,
            last_flush: Instant::now(),
            last_tray_total: today_total,
            last_tray_paused: false,
            last_tray_update: Instant::now() - Duration::from_secs(10),
            pending_retheme: false,
            pending_relocale: false,
            pending_quit_from_close: false,
        }
    }

    pub fn build_themes(settings: &AppSettings) -> (Theme, Theme) {
        let accent = Color::hex(settings.palette.accent_hex());
        let mut light = Theme::light().with_accent(accent);
        light.accent_foreground = Color::hex(0xffffff);
        let dark = Theme::dark().with_accent(accent);
        (light, dark)
    }

    pub fn appearance(mode: ThemeMode) -> Appearance {
        match mode {
            ThemeMode::System => Appearance::System,
            ThemeMode::Light => Appearance::Light,
            ThemeMode::Dark => Appearance::Dark,
        }
    }

    pub fn main_window_options(&self) -> Options {
        let (light, dark) = Self::build_themes(&self.settings);
        let icon = app_icon(self.settings.palette.accent_hex(), self.hook.is_paused());
        let lang = self.settings.language;
        Options::new(lang.window_title())
            .app_id(APP_ID)
            .size(980, 720)
            .min_size(760, 560)
            .centered()
            .icon(icon)
            .locale(lang.cpui_locale())
            .themes(light, dark)
            .appearance(Self::appearance(self.settings.theme_mode))
    }

    fn set_notice(&mut self, msg: impl Into<String>) {
        self.status_notice = Some((msg.into(), Instant::now()));
    }

    fn active_notice(&mut self) -> Option<&str> {
        if let Some((_, at)) = &self.status_notice
            && at.elapsed() > Duration::from_secs(5)
        {
            self.status_notice = None;
        }
        self.status_notice.as_ref().map(|(s, _)| s.as_str())
    }

    fn flush_now(&mut self) {
        if let Err(err) = self
            .storage
            .flush_dirty(&mut self.store, &self.settings.device_id)
        {
            self.set_notice(format!("Save error: {err}"));
        }
        self.last_flush = Instant::now();
    }

    fn sync_resolve_app(&self) {
        let need = self.settings.track_apps || !self.settings.ignored_apps.is_empty();
        self.hook.set_resolve_app(need);
    }

    fn switch_data_dir(&mut self, custom: Option<String>) {
        // Flush pending local writes to current directory before switching.
        self.flush_now();
        self.settings.custom_data_dir = custom;
        self.storage
            .apply_custom_data_dir(self.settings.custom_data_dir.as_deref());
        self.store = self.storage.load_store(&self.settings.device_id);
        let files = self.store.synced_source_files;
        self.save_settings();
        self.set_notice(self.settings.language.notice_dir_updated(files));
    }

    fn save_settings(&mut self) {
        if let Err(err) = self.storage.save_settings(&self.settings) {
            self.set_notice(format!("Settings error: {err}"));
        }
    }

    fn rebuild_tray_menu(&self) {
        let Some(ref tray) = self.tray else {
            return;
        };
        let lang = self.settings.language;
        let paused = self.hook.is_paused();
        let pause_label = if paused {
            lang.tray_resume()
        } else {
            lang.tray_pause()
        };
        let menu = TrayMenu::new()
            .item(TrayItem::new("open", lang.tray_open()))
            .item(TrayItem::new("toggle_pause", pause_label))
            .separator()
            .item(TrayItem::new("quit", lang.tray_quit()));
        tray.set_menu(&menu);

        let today = Local::now().date_naive();
        let count = self.store.day_count(today);
        tray.set_tooltip(&lang.tray_tooltip(paused, count));
        let bmp = app_icon(self.settings.palette.accent_hex(), paused);
        tray.set_icon(&bmp);
    }

    fn sync_global_shortcut(&mut self, app_waker: Option<cpui::Waker>) {
        if self.settings.enable_global_shortcut {
            if self.shortcuts.is_none()
                && let Ok(gs) = GlobalShortcuts::new(APP_ID)
            {
                if let Some(w) = app_waker {
                    gs.wake_with(w);
                }
                if let Some(sc) = Shortcut::parse(GLOBAL_HOTKEY) {
                    let _ = gs.register(sc, "Toggle Dazi dashboard");
                }
                self.shortcuts = Some(gs);
            }
        } else {
            self.shortcuts = None;
        }
    }

    fn toggle_pause(&mut self) {
        let next = !self.hook.is_paused();
        self.hook.set_paused(next);
        if next {
            self.flush_now();
        }
        self.rebuild_tray_menu();
        self.last_tray_paused = next;
    }

    fn scoped_stats(&self) -> (AggregatedStats, String) {
        let lang = self.settings.language;
        match self.scope {
            ScopeRange::SelectedDay => {
                let today = Local::now().date_naive();
                let label = if self.selected_date == today {
                    lang.scope_today_label(self.selected_date)
                } else {
                    self.selected_date.format("%Y-%m-%d").to_string()
                };
                (self.store.aggregate_day(self.selected_date), label)
            }
            ScopeRange::Last7Days => (
                self.store.aggregate_last_n_days(Local::now().date_naive(), 7),
                lang.scope_last_7d().to_owned(),
            ),
            ScopeRange::WholeYear => (
                self.store.aggregate_year(self.selected_year),
                lang.scope_year_label(self.selected_year),
            ),
        }
    }

    // -------------------------------------------------------------------------
    // UI Sections
    // -------------------------------------------------------------------------

    fn render_header(&mut self, ui: &mut Ui<'_>) {
        let lang = self.settings.language;
        let paused = self.hook.is_paused();
        let kpm = self.store.live_kpm();
        let theme = ui.theme();

        ui.row()
            .w_fill()
            .px(20)
            .py(10)
            .gap(12)
            .items_center()
            .bg(theme.surface)
            .children(|ui| {
                // Brand + Live Status
                ui.row().gap(8).items_center().children(|ui| {
                    ui.icon(IconName::Keyboard)
                        .size(20)
                        .text_color(theme.accent);
                    ui.heading(lang.app_name());
                    if paused {
                        ui.badge(lang.status_paused()).warning();
                    } else if kpm > 0 {
                        ui.badge(lang.status_live_kpm(kpm)).success();
                    } else {
                        ui.badge(lang.status_recording()).success();
                    }
                });

                ui.spacer();

                // Main Navigation Segmented Control
                ui.segmented(&mut self.tab).small().children(|g| {
                    g.item(Tab::Overview, lang.tab_overview());
                    g.item(Tab::Keyboard, lang.tab_keyboard());
                    g.item(Tab::Shortcuts, lang.tab_shortcuts());
                    g.item(Tab::Year, lang.tab_year());
                    g.item(Tab::Settings, lang.tab_settings());
                });

                ui.spacer();

                // Quick actions: Pause/Resume & Theme switch
                let pause_btn = ui
                    .button(if paused {
                        lang.btn_resume()
                    } else {
                        lang.btn_pause()
                    })
                    .icon(if paused {
                        IconName::Play
                    } else {
                        IconName::Pause
                    })
                    .small()
                    .outline();
                if pause_btn.clicked() {
                    self.toggle_pause();
                }

                let is_dark = ui.theme().is_dark();
                let theme_btn = ui
                    .button("")
                    .icon(if is_dark {
                        IconName::Sun
                    } else {
                        IconName::Moon
                    })
                    .small()
                    .ghost()
                    .tooltip(if is_dark {
                        lang.tooltip_to_light()
                    } else {
                        lang.tooltip_to_dark()
                    });
                if theme_btn.clicked() {
                    self.settings.theme_mode = if is_dark {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    ui.set_appearance(Self::appearance(self.settings.theme_mode));
                    self.save_settings();
                }
            });
    }

    fn render_overview(&mut self, ui: &mut Ui<'_>) {
        let lang = self.settings.language;
        let today = Local::now().date_naive();
        let now_hour = Local::now().hour() as usize;
        let today_rec = self.store.day(today).cloned().unwrap_or_default();
        let year_summary = self.store.year_summary(self.selected_year, today);
        let live_kpm = self.store.live_kpm();

        // 1. Today's 4 Hero KPI Cards
        ui.grid_cols(4)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                // Card 1: Today total + Goal progress
                ui.card().gap(8).children(|ui| {
                    kpi_stat(
                        ui,
                        lang.kpi_today_keys(),
                        format_number(today_rec.total),
                        Some(lang.unit_keys()),
                    );
                    let goal = self.settings.daily_goal.max(1);
                    let pct = (today_rec.total as f64 / goal as f64).min(1.0);
                    ui.progress(pct).w_fill();
                    ui.text(lang.kpi_goal_sub(
                        goal,
                        (today_rec.total as f64 / goal as f64) * 100.0,
                    ))
                    .text_sm()
                    .muted();
                });

                // Card 2: Today active time + span
                ui.card().gap(8).children(|ui| {
                    kpi_stat(
                        ui,
                        lang.kpi_active_time(),
                        lang.format_duration(today_rec.active_minutes()),
                        None,
                    );
                    let span = match (today_rec.first_minute, today_rec.last_minute) {
                        (Some(a), Some(b)) => {
                            lang.kpi_span(&format_minute_of_day(a), &format_minute_of_day(b))
                        }
                        _ => lang.no_records_today().to_owned(),
                    };
                    ui.text(span).text_sm().muted();
                });

                // Card 3: Streak
                ui.card().gap(8).children(|ui| {
                    kpi_stat(
                        ui,
                        lang.kpi_streak(),
                        year_summary.current_streak,
                        Some(lang.unit_days()),
                    );
                    ui.text(lang.kpi_streak_sub(
                        self.selected_year,
                        year_summary.longest_streak,
                        year_summary.active_days,
                    ))
                    .text_sm()
                    .muted();
                });

                // Card 4: Speed / Peak Hour
                ui.card().gap(8).children(|ui| {
                    kpi_stat(
                        ui,
                        lang.kpi_peak_kpm(),
                        today_rec.peak_kpm,
                        Some(lang.unit_kpm()),
                    );
                    let sub = if live_kpm > 0 {
                        lang.kpi_live_1m(live_kpm)
                    } else if let Some((h, c)) = today_rec.peak_hour() {
                        lang.kpi_busiest_hour(h, c)
                    } else {
                        lang.kpi_idle().to_owned()
                    };
                    ui.text(sub).text_sm().muted();
                });
            });

        // 2. Annual GitHub-Style Heatmap Card
        ui.card().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                let accent = ui.theme().accent;
                ui.icon(IconName::Calendar).size(16).text_color(accent);
                ui.heading(lang.heatmap_title(self.selected_year));
                ui.badge(lang.year_total_badge(year_summary.total));
                ui.spacer();

                if ui
                    .button("")
                    .icon(IconName::ChevronLeft)
                    .small()
                    .outline()
                    .clicked()
                {
                    self.selected_year -= 1;
                }
                ui.text(format_args!("{}", self.selected_year)).font_medium();
                if ui
                    .button("")
                    .icon(IconName::ChevronRight)
                    .small()
                    .outline()
                    .clicked()
                {
                    self.selected_year += 1;
                }
                if (self.selected_year != today.year() || self.selected_date != today)
                    && ui.button(lang.btn_today()).small().ghost().clicked()
                {
                    self.selected_year = today.year();
                    self.selected_date = today;
                }
            });

            let scale_max = year_summary
                .max_day_count
                .max(self.settings.daily_goal / 2)
                .max(200);
            let hm = draw_year_heatmap(
                ui,
                &self.store,
                self.selected_year,
                today,
                self.selected_date,
                self.settings.palette,
                scale_max,
                lang,
            );
            if let Some(clicked_date) = hm.clicked {
                self.selected_date = clicked_date;
            }

            // Bottom readout & intensity legend
            let inspect_date = hm.hovered.unwrap_or(self.selected_date);
            let inspect_rec = self.store.day(inspect_date);
            let dark = ui.theme().is_dark();
            let palette = self.settings.palette;

            ui.row().w_fill().items_center().gap(8).children(|ui| {
                let prefix = lang.heatmap_prefix(hm.hovered.is_some(), inspect_date == today);
                if let Some(rec) = inspect_rec
                    && rec.total > 0
                {
                    let span = match (rec.first_minute, rec.last_minute) {
                        (Some(a), Some(b)) => {
                            format!(" · {}–{}", format_minute_of_day(a), format_minute_of_day(b))
                        }
                        _ => String::new(),
                    };
                    ui.text(lang.heatmap_filled_readout(
                        prefix,
                        inspect_date,
                        rec.total,
                        rec.active_minutes(),
                        &span,
                    ))
                    .text_sm()
                    .muted();
                } else {
                    ui.text(lang.heatmap_empty_readout(prefix, inspect_date))
                        .text_sm()
                        .muted();
                }

                ui.spacer();

                // Color legend
                ui.row().gap(4).items_center().children(|ui| {
                    ui.text(lang.legend_less()).text_sm().muted();
                    ui.canvas(72, 12).pointer_events_none().paint(|p| {
                        for lvl in 0..=4usize {
                            let c = heat_color(lvl, palette, dark);
                            p.rounded(cpui::Rect::new(lvl as f32 * 15.0, 0.0, 12.0, 12.0), 2.5, c);
                        }
                    });
                    ui.text(lang.legend_more()).text_sm().muted();
                });
            });
        });

        // 3. Selected Day 24-Hour Distribution Card
        let sel_date = self.selected_date;
        let sel_rec = self.store.day(sel_date).cloned().unwrap_or_default();
        let highlight_hour = (sel_date == today).then_some(now_hour);

        ui.card().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                let accent = ui.theme().accent;
                ui.icon(IconName::Clock).size(16).text_color(accent);
                ui.heading(lang.hourly_title(sel_date, sel_date == today));
                ui.badge(lang.total_badge(sel_rec.total));
                ui.spacer();

                if ui
                    .button("")
                    .icon(IconName::ChevronLeft)
                    .small()
                    .outline()
                    .clicked()
                    && let Some(prev) = sel_date.pred_opt()
                {
                    self.selected_date = prev;
                    self.selected_year = prev.year();
                }
                if ui
                    .button("")
                    .icon(IconName::ChevronRight)
                    .small()
                    .outline()
                    .clicked()
                    && let Some(next) = sel_date.succ_opt()
                {
                    self.selected_date = next;
                    self.selected_year = next.year();
                }
            });

            let hovered_hour =
                draw_hourly_chart(ui, &sel_rec.hourly, highlight_hour, self.settings.palette);

            ui.row().w_fill().items_center().gap(12).children(|ui| {
                if let Some(h) = hovered_hour {
                    let count = sel_rec.hourly[h];
                    let mins = sel_rec.hourly_active_mins[h];
                    let pct = if sel_rec.total > 0 {
                        count as f64 / sel_rec.total as f64 * 100.0
                    } else {
                        0.0
                    };
                    ui.text(lang.hourly_hover_readout(h, count, mins, pct))
                        .text_sm();
                } else if let Some((peak_h, peak_c)) = sel_rec.peak_hour() {
                    let span = match (sel_rec.first_minute, sel_rec.last_minute) {
                        (Some(a), Some(b)) => format!(
                            " · {} → {}",
                            format_minute_of_day(a),
                            format_minute_of_day(b)
                        ),
                        _ => String::new(),
                    };
                    ui.text(lang.hourly_peak_readout(peak_h, peak_c, &span))
                        .text_sm()
                        .muted();
                } else {
                    ui.text(lang.hourly_empty_readout()).text_sm().muted();
                }
            });
        });
    }

    fn render_scope_bar(&mut self, ui: &mut Ui<'_>, title: &str, scope_label: &str, total: u64) {
        let lang = self.settings.language;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.heading(title);
            ui.badge(format_args!(
                "{scope_label} · {} {}",
                format_number(total),
                lang.unit_keys()
            ));
            ui.spacer();
            ui.segmented(&mut self.scope).small().children(|g| {
                g.item(ScopeRange::SelectedDay, lang.scope_selected_day());
                g.item(ScopeRange::Last7Days, lang.scope_last_7d());
                g.item(ScopeRange::WholeYear, lang.scope_whole_year());
            });
        });
    }

    fn render_keyboard_tab(&mut self, ui: &mut Ui<'_>) {
        let lang = self.settings.language;
        let (stats, scope_label) = self.scoped_stats();
        self.render_scope_bar(ui, lang.kbd_page_title(), &scope_label, stats.total);

        // 1. Full ANSI Keyboard Heatmap
        ui.card().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                ui.heading(lang.kbd_heatmap_title());
                ui.spacer();
                ui.text(lang.kbd_heatmap_hint()).text_sm().muted();
            });

            let hovered = draw_keyboard_heatmap(ui, &stats, self.settings.palette);
            ui.row().w_fill().items_center().children(|ui| {
                if let Some(hk) = hovered {
                    let pct = if stats.total > 0 {
                        hk.count as f64 / stats.total as f64 * 100.0
                    } else {
                        0.0
                    };
                    ui.text(lang.kbd_hover_readout(
                        lang.friendly_key_name(hk.id),
                        hk.count,
                        pct,
                    ))
                    .text_sm();
                } else {
                    let top3: Vec<String> = stats
                        .top_keys(3)
                        .into_iter()
                        .map(|(k, v)| format!("{} ({})", short_display_name(k), format_number(v)))
                        .collect();
                    if top3.is_empty() {
                        ui.text(lang.kbd_empty()).text_sm().muted();
                    } else {
                        ui.text(lang.kbd_most_pressed(&top3.join("  ·  ")))
                            .text_sm()
                            .muted();
                    }
                }
            });
        });

        // 2. A-Z Alphabet Frequency Chart
        ui.card().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.heading(lang.az_title());
                ui.spacer();
                ui.segmented(&mut self.sort_alphabet_by_freq)
                    .small()
                    .children(|g| {
                        g.item(false, lang.sort_az());
                        g.item(true, lang.sort_freq());
                    });
            });

            let hovered_letter =
                draw_alphabet_chart(ui, &stats, self.sort_alphabet_by_freq, self.settings.palette);
            let letter_total = stats.categories[0];
            if let Some((ltr, cnt)) = hovered_letter {
                let pct = if letter_total > 0 {
                    cnt as f64 / letter_total as f64 * 100.0
                } else {
                    0.0
                };
                ui.text(lang.az_hover(ltr, cnt, pct)).text_sm();
            } else {
                let pct = if stats.total > 0 {
                    letter_total as f64 / stats.total as f64 * 100.0
                } else {
                    0.0
                };
                ui.text(lang.az_summary(letter_total, pct))
                    .text_sm()
                    .muted();
            }
        });

        // 3. Bottom 2-column row: Top 10 Keys + Categories & Hand Balance
        ui.grid_cols(2)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                // Left: Top 10 Keys
                ui.card().gap(8).children(|ui| {
                    ui.heading(lang.top_keys_title());
                    let top = stats.top_keys(10);
                    if top.is_empty() {
                        ui.text(lang.no_data()).text_sm().muted();
                    } else {
                        let max_k = top[0].1.max(1);
                        for (idx, (k, count)) in top.into_iter().enumerate() {
                            ui.key(idx, |ui| {
                                let pct = if stats.total > 0 {
                                    count as f64 / stats.total as f64 * 100.0
                                } else {
                                    0.0
                                };
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.text(format_args!("{:>2}.", idx + 1))
                                        .text_sm()
                                        .muted()
                                        .w(24);
                                    ui.kbd(short_display_name(k));
                                    ui.progress(count as f64 / max_k as f64).w_fill();
                                    ui.text(format_args!(
                                        "{} ({pct:.1}%)",
                                        format_number(count)
                                    ))
                                    .text_sm()
                                    .muted();
                                });
                            });
                        }
                    }
                });

                // Right: Categories + Left/Right Hand Balance
                ui.column().gap(12).children(|ui| {
                    ui.card().gap(8).children(|ui| {
                        ui.heading(lang.key_categories_title());
                        let cats = [
                            KeyCategory::Letter,
                            KeyCategory::EditNav,
                            KeyCategory::Modifier,
                            KeyCategory::Digit,
                            KeyCategory::Symbol,
                            KeyCategory::Function,
                        ];
                        let total = stats.total.max(1);
                        for cat in cats {
                            let c = stats.categories[AggregatedStats::category_index(cat)];
                            let frac = c as f64 / total as f64;
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.text(lang.category_label(cat)).text_sm().w(96);
                                ui.progress(frac).w_fill();
                                ui.text(format_args!(
                                    "{} ({:.1}%)",
                                    format_number(c),
                                    frac * 100.0
                                ))
                                .text_sm()
                                .muted();
                            });
                        }
                    });

                    ui.card().gap(8).children(|ui| {
                        ui.heading(lang.hand_balance_title());
                        let lr_total = stats.left_hand + stats.right_hand;
                        if lr_total == 0 {
                            ui.text(lang.no_data()).text_sm().muted();
                        } else {
                            let left_pct = stats.left_hand as f64 / lr_total as f64;
                            let right_pct = 1.0 - left_pct;
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(lang.hand_left(stats.left_hand, left_pct * 100.0))
                                    .text_sm();
                                ui.text(lang.hand_right(stats.right_hand, right_pct * 100.0))
                                    .text_sm();
                            });
                            ui.progress(left_pct).w_fill();
                            ui.text(lang.hand_thumb(stats.thumb)).text_sm().muted();
                        }
                    });
                });
            });
    }

    fn render_shortcuts_tab(&mut self, ui: &mut Ui<'_>) {
        let lang = self.settings.language;
        let (stats, scope_label) = self.scoped_stats();
        let total_sc: u64 = stats.shortcuts.values().sum();
        self.render_scope_bar(ui, lang.shortcuts_page_title(), &scope_label, total_sc);

        // Classic 4 shortcut cards: Ctrl+C, Ctrl+V, Ctrl+Z, Ctrl+S
        let c_copy = stats.shortcuts.get("Ctrl+C").copied().unwrap_or(0)
            + stats.shortcuts.get("Cmd+C").copied().unwrap_or(0);
        let c_paste = stats.shortcuts.get("Ctrl+V").copied().unwrap_or(0)
            + stats.shortcuts.get("Cmd+V").copied().unwrap_or(0);
        let c_undo = stats.shortcuts.get("Ctrl+Z").copied().unwrap_or(0)
            + stats.shortcuts.get("Cmd+Z").copied().unwrap_or(0);
        let c_save = stats.shortcuts.get("Ctrl+S").copied().unwrap_or(0)
            + stats.shortcuts.get("Cmd+S").copied().unwrap_or(0);

        ui.grid_cols(4)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                let mod_prefix = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
                for (key, title, count) in [
                    ("C", lang.sc_copy(), c_copy),
                    ("V", lang.sc_paste(), c_paste),
                    ("Z", lang.sc_undo(), c_undo),
                    ("S", lang.sc_save(), c_save),
                ] {
                    ui.card().gap(6).children(|ui| {
                        ui.row().items_center().gap(6).children(|ui| {
                            ui.kbd(format_args!("{mod_prefix}+{key}"));
                            ui.text(title).text_sm().muted();
                        });
                        kpi_stat(ui, "", format_number(count), Some(lang.unit_keys()));
                    });
                }
            });

        // Two-column detail: Top Shortcuts + Top Apps
        ui.grid_cols(2)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                // Left: Top Shortcuts
                ui.card().gap(8).children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.heading(lang.shortcuts_rank_title());
                        ui.spacer();
                        ui.text(lang.shortcuts_distinct(stats.shortcuts.len()))
                            .text_sm()
                            .muted();
                    });

                    let top_sc = stats.top_shortcuts(18);
                    if top_sc.is_empty() {
                        ui.text(lang.shortcuts_empty()).text_sm().muted();
                    } else {
                        let max_c = top_sc[0].1.max(1);
                        for (idx, (name, count)) in top_sc.into_iter().enumerate() {
                            ui.key(idx, |ui| {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.text(format_args!("{:>2}.", idx + 1))
                                        .text_sm()
                                        .muted()
                                        .w(24);
                                    ui.kbd(name);
                                    ui.progress(count as f64 / max_c as f64).w_fill();
                                    ui.text(format_args!(
                                        "{} {}",
                                        format_number(count),
                                        lang.unit_keys()
                                    ))
                                    .text_sm()
                                    .muted();
                                });
                            });
                        }
                    }
                });

                // Right: Top Foreground Apps
                ui.card().gap(8).children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.heading(lang.apps_rank_title());
                        ui.spacer();
                        if !self.settings.track_apps {
                            ui.badge(lang.apps_disabled_badge()).warning();
                        } else {
                            ui.text(lang.apps_privacy_hint()).text_sm().muted();
                        }
                    });

                    let top_apps = stats.top_apps(18);
                    if top_apps.is_empty() {
                        ui.text(lang.no_data()).text_sm().muted();
                    } else {
                        let max_a = top_apps[0].1.max(1);
                        let app_sum: u64 = stats.apps.values().sum::<u64>().max(1);
                        for (idx, (app_name, count)) in top_apps.into_iter().enumerate() {
                            ui.key(idx, |ui| {
                                let pct = count as f64 / app_sum as f64 * 100.0;
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    let muted = ui.theme().muted_foreground;
                                    ui.icon(IconName::Terminal).size(14).text_color(muted);
                                    ui.text(app_name).text_sm().w(120).truncate();
                                    ui.progress(count as f64 / max_a as f64).w_fill();
                                    ui.text(format_args!(
                                        "{} ({pct:.1}%)",
                                        format_number(count)
                                    ))
                                    .text_sm()
                                    .muted();
                                });
                            });
                        }
                    }
                });
            });
    }

    fn render_year_tab(&mut self, ui: &mut Ui<'_>) {
        let lang = self.settings.language;
        let today = Local::now().date_naive();
        let summary = self.store.year_summary(self.selected_year, today);

        ui.row().w_fill().items_center().gap(8).children(|ui| {
            let accent = ui.theme().accent;
            ui.icon(IconName::Award).size(18).text_color(accent);
            ui.heading(lang.year_report_title(self.selected_year));
            ui.spacer();
            if ui
                .button(lang.btn_export_poster())
                .icon(IconName::Download)
                .small()
                .primary()
                .clicked()
            {
                let stamp = Local::now().format("%Y%m%d_%H%M%S");
                let dest = self
                    .storage
                    .exports_dir()
                    .join(format!("dazi_poster_{}_{stamp}.png", self.selected_year));
                let theme = ui.theme();
                match export_annual_poster_png(
                    &self.store,
                    self.selected_year,
                    self.settings.palette,
                    lang,
                    self.settings.daily_goal,
                    theme,
                    dest,
                ) {
                    Ok(path) => {
                        let p = path.display().to_string();
                        self.last_poster_path = Some(path);
                        self.set_notice(lang.notice_poster_exported(&p));
                    }
                    Err(err) => self.set_notice(format!("Poster error: {err}")),
                }
            }
            if ui
                .button("")
                .icon(IconName::ChevronLeft)
                .small()
                .outline()
                .clicked()
            {
                self.selected_year -= 1;
            }
            ui.text(format_args!("{}", self.selected_year)).font_medium();
            if ui
                .button("")
                .icon(IconName::ChevronRight)
                .small()
                .outline()
                .clicked()
            {
                self.selected_year += 1;
            }
        });

        if let Some(poster_path) = self.last_poster_path.clone() {
            let msg_opt = self.active_notice().map(str::to_owned);
            if let Some(msg) = msg_opt {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.badge(&msg).success();
                    if ui
                        .button(lang.btn_reveal_download())
                        .icon(IconName::History)
                        .small()
                        .outline()
                        .clicked()
                    {
                        reveal_path(&poster_path);
                    }
                });
            }
        }

        // 4 Annual KPIs
        ui.grid_cols(4)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                ui.card().children(|ui| {
                    kpi_stat(
                        ui,
                        lang.year_kpi_total(),
                        format_number(summary.total),
                        Some(lang.unit_keys()),
                    );
                });
                ui.card().children(|ui| {
                    kpi_stat(
                        ui,
                        lang.year_kpi_active_days(),
                        summary.active_days,
                        Some(lang.unit_days()),
                    );
                });
                ui.card().children(|ui| {
                    kpi_stat(
                        ui,
                        lang.year_kpi_daily_avg(),
                        format_number(summary.daily_avg),
                        Some(lang.unit_per_day()),
                    );
                });
                ui.card().children(|ui| {
                    kpi_stat(
                        ui,
                        lang.year_kpi_active_time(),
                        lang.format_duration(summary.total_active_minutes),
                        None,
                    );
                });
            });

        // Monthly Bar Chart
        ui.card().w_fill().gap(8).children(|ui| {
            ui.heading(lang.monthly_trend_title());
            let months = lang.months();
            let hov = draw_labeled_bar_chart(
                ui,
                &months,
                &summary.monthly_totals,
                168.0,
                self.settings.palette,
            );
            if let Some(m) = hov {
                ui.text(lang.monthly_hover(
                    self.selected_year,
                    months[m],
                    summary.monthly_totals[m],
                ))
                .text_sm();
            } else {
                ui.text(lang.hover_bar_hint()).text_sm().muted();
            }
        });

        // Bottom 2-column: Weekday Habits + Fun Milestones
        ui.grid_cols(2)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                ui.card().gap(8).children(|ui| {
                    ui.heading(lang.weekday_title());
                    let weekdays = lang.weekdays();
                    let hov = draw_labeled_bar_chart(
                        ui,
                        &weekdays,
                        &summary.weekday_totals,
                        160.0,
                        self.settings.palette,
                    );
                    if let Some(w) = hov {
                        let pct = if summary.total > 0 {
                            summary.weekday_totals[w] as f64 / summary.total as f64 * 100.0
                        } else {
                            0.0
                        };
                        ui.text(lang.weekday_hover(
                            weekdays[w],
                            summary.weekday_totals[w],
                            pct,
                        ))
                        .text_sm();
                    } else {
                        let weekday_sum: u64 = summary.weekday_totals[0..5].iter().sum();
                        let weekend_sum: u64 = summary.weekday_totals[5..7].iter().sum();
                        ui.text(lang.weekday_vs_weekend(weekday_sum, weekend_sum))
                            .text_sm()
                            .muted();
                    }
                });

                ui.card().gap(10).children(|ui| {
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

                    let finger_meters = summary.total as f64 * 0.019;
                    let pages = summary.total as f64 / 2500.0;

                    let labels = lang.milestone_labels();
                    let values = [
                        peak_day_str,
                        peak_hour_str,
                        format!("{} {}", summary.longest_streak, lang.unit_days()),
                        format!("{} {}", summary.peak_kpm, lang.unit_kpm()),
                        lang.format_distance(finger_meters),
                        lang.format_pages(pages),
                    ];
                    for (label, val) in labels.into_iter().zip(values) {
                        ui.row()
                            .w_fill()
                            .justify_between()
                            .items_center()
                            .children(|ui| {
                                ui.text(label).text_sm().muted();
                                ui.text(val).text_sm().font_medium();
                            });
                    }
                });
            });
    }

    fn render_settings_tab(&mut self, ui: &mut Ui<'_>) {
        let lang = self.settings.language;
        ui.heading(lang.settings_title());

        let mut settings_changed = false;

        ui.grid_cols(2)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                // Left: Appearance, Language & Goal
                ui.card().gap(12).children(|ui| {
                    ui.heading(lang.settings_appearance_card());

                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(lang.label_language()).text_sm();
                            if ui
                                .select(&mut self.settings.language, Language::ALL)
                                .changed()
                            {
                                self.pending_relocale = true;
                                settings_changed = true;
                            }
                        });

                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(lang.label_theme_mode()).text_sm();
                            let modes = lang.theme_mode_options();
                            if ui.select(&mut self.settings.theme_mode, &modes).changed() {
                                ui.set_appearance(Self::appearance(self.settings.theme_mode));
                                settings_changed = true;
                            }
                        });

                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(lang.label_palette()).text_sm();
                            let palettes = lang.palette_options();
                            if ui.select(&mut self.settings.palette, &palettes).changed() {
                                self.pending_retheme = true;
                                settings_changed = true;
                            }
                        });

                    ui.separator();

                    ui.column().w_fill().gap(6).children(|ui| {
                        ui.row().w_fill().justify_between().children(|ui| {
                            ui.text(lang.label_daily_goal()).text_sm();
                            ui.text(format_args!(
                                "{} {}",
                                format_number(self.settings.daily_goal),
                                lang.unit_per_day()
                            ))
                            .text_sm()
                            .font_medium();
                        });
                        let mut goal_k = (self.settings.daily_goal / 500).clamp(2, 60) as u32;
                        if ui.slider(&mut goal_k, 2..=60).changed() {
                            self.settings.daily_goal = u64::from(goal_k) * 500;
                            settings_changed = true;
                        }
                    });
                });

                // Right: Behavior & System Integration
                ui.card().gap(12).children(|ui| {
                    ui.heading(lang.settings_bg_card());

                    if ui
                        .switch(&mut self.autostart_enabled, lang.switch_autostart())
                        .changed()
                    {
                        match autostart::set_enabled(self.autostart_enabled) {
                            Ok(()) => self.set_notice(if self.autostart_enabled {
                                lang.notice_autostart_on()
                            } else {
                                lang.notice_autostart_off()
                            }),
                            Err(e) => {
                                self.autostart_enabled = autostart::is_enabled();
                                self.set_notice(e);
                            }
                        }
                    }

                    if ui
                        .switch(
                            &mut self.settings.close_to_tray,
                            lang.switch_close_to_tray(),
                        )
                        .changed()
                    {
                        settings_changed = true;
                    }

                    if ui
                        .switch(&mut self.settings.track_apps, lang.switch_track_apps())
                        .changed()
                    {
                        self.sync_resolve_app();
                        settings_changed = true;
                    }

                    if ui
                        .switch(
                            &mut self.settings.enable_global_shortcut,
                            lang.switch_global_hotkey(),
                        )
                        .changed()
                    {
                        let waker = ui.waker();
                        self.sync_global_shortcut(Some(waker));
                        settings_changed = true;
                    }

                    ui.separator();

                    // Feature 6: Optional gentle wrist-rest reminder
                    if ui
                        .switch(
                            &mut self.settings.rest_reminder_enabled,
                            lang.switch_rest_reminder(),
                        )
                        .changed()
                    {
                        self.session_start = None;
                        self.last_key_at = None;
                        settings_changed = true;
                    }
                    if self.settings.rest_reminder_enabled {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.text(lang.label_rest_interval(self.settings.rest_reminder_mins))
                                .text_sm()
                                .muted();
                            let mut mins = self.settings.rest_reminder_mins.clamp(15, 120);
                            if ui.slider(&mut mins, 15..=120).changed() {
                                self.settings.rest_reminder_mins = mins;
                                settings_changed = true;
                            }
                        });
                    }

                    ui.separator();

                    // Feature 1: App Blacklist (e.g. games)
                    ui.column().w_fill().gap(6).children(|ui| {
                        ui.text(lang.label_ignored_apps()).text_sm();
                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                            let inp = ui
                                .text_input(&mut self.ignored_apps_input)
                                .placeholder(lang.placeholder_ignored_apps())
                                .w_fill()
                                .response();
                            let apply = ui.button(lang.btn_apply()).small().outline().clicked();
                            if apply || inp.submitted() {
                                self.settings.ignored_apps =
                                    parse_ignored_apps_csv(&self.ignored_apps_input);
                                self.ignored_apps_input = self.settings.ignored_apps.join(", ");
                                self.sync_resolve_app();
                                self.set_notice(
                                    lang.notice_blacklist_saved(self.settings.ignored_apps.len()),
                                );
                                settings_changed = true;
                            }
                        });
                    });

                    ui.text(lang.close_behavior_tip(self.settings.close_to_tray))
                        .text_sm()
                        .muted();
                });
            });

        // Data Management, Multi-Device Sync & Privacy Card
        if let Some([chosen]) = ui.file_dialog_result("sync_data_dir") {
            let dir_str = chosen.to_string_lossy().into_owned();
            self.switch_data_dir(Some(dir_str));
        }

        ui.card().w_fill().gap(10).children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.heading(lang.settings_data_card());
                ui.spacer();
                ui.badge(lang.sync_files_badge(self.store.synced_source_files));
            });

            let dir_str = self.storage.data_dir().display().to_string();
            ui.text(lang.label_data_dir(&dir_str)).text_sm().muted();

            // Multi-device ID & folder picker row
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text(lang.label_device_id()).text_sm();
                let dev_inp = ui
                    .text_input(&mut self.device_id_input)
                    .w(180)
                    .response();
                if ui.button(lang.btn_apply()).small().outline().clicked() || dev_inp.submitted() {
                    let clean = sanitize_device_id(&self.device_id_input);
                    if clean != self.settings.device_id {
                        self.flush_now();
                        self.settings.device_id = clean.clone();
                        self.device_id_input = clean;
                        self.store = self.storage.load_store(&self.settings.device_id);
                        settings_changed = true;
                        self.set_notice(lang.notice_dir_updated(self.store.synced_source_files));
                    }
                }
                ui.spacer();
                if ui
                    .button(lang.btn_choose_dir())
                    .icon(IconName::Settings)
                    .small()
                    .outline()
                    .clicked()
                {
                    let dlg = FileDialog::open_folder()
                        .title(lang.btn_choose_dir())
                        .directory(self.storage.data_dir());
                    ui.show_file_dialog("sync_data_dir", dlg);
                }
                if self.settings.custom_data_dir.is_some()
                    && ui.button(lang.btn_reset_dir()).small().ghost().clicked()
                {
                    self.switch_data_dir(None);
                }
                if ui
                    .button(lang.btn_reload_dir())
                    .icon(IconName::Refresh)
                    .small()
                    .ghost()
                    .clicked()
                {
                    self.flush_now();
                    self.store = self.storage.load_store(&self.settings.device_id);
                    self.set_notice(lang.notice_dir_updated(self.store.synced_source_files));
                }
            });

            ui.text(lang.sync_hint()).text_sm().muted();

            ui.row().gap(8).items_center().children(|ui| {
                if ui
                    .button(lang.btn_save_now())
                    .icon(IconName::Save)
                    .outline()
                    .clicked()
                {
                    self.flush_now();
                    self.set_notice(lang.notice_saved());
                }
                if ui
                    .button(lang.btn_export_csv(self.selected_year))
                    .icon(IconName::Download)
                    .outline()
                    .clicked()
                {
                    match self.storage.export_year_csv(&self.store, self.selected_year) {
                        Ok(path) => {
                            let p = path.display().to_string();
                            self.set_notice(lang.notice_exported(&p));
                        }
                        Err(err) => self.set_notice(format!("Export failed: {err}")),
                    }
                }
                if ui
                    .button(lang.btn_open_folder())
                    .icon(IconName::History)
                    .ghost()
                    .clicked()
                {
                    self.storage.open_data_folder();
                }
            });

            if let Some(msg) = self.active_notice() {
                ui.badge(msg).tone(Tone::Accent);
            }

            ui.separator();
            ui.text(lang.privacy_note()).text_sm().muted();
        });

        // Version Update & About / Rights 2-column row
        ui.grid_cols(2)
            .w_fill()
            .gap(12)
            .items_stretch()
            .children(|ui| {
                // Left: Manual Version Update Card
                ui.card().gap(10).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        let accent = ui.theme().accent;
                        ui.icon(IconName::Refresh).size(16).text_color(accent);
                        ui.heading(lang.update_card_title());
                        ui.spacer();
                        ui.badge(format_args!("v{CURRENT_VERSION}"));
                    });

                    ui.text(lang.update_manual_hint()).text_sm().muted();

                    // Status banner & action buttons
                    let mut trigger_check = false;
                    let mut trigger_download: Option<ReleaseInfo> = None;

                    match &self.update_state {
                        UpdateUiState::Idle => {
                            ui.row().gap(8).items_center().children(|ui| {
                                if ui
                                    .button(lang.btn_check_update())
                                    .icon(IconName::Refresh)
                                    .primary()
                                    .clicked()
                                {
                                    trigger_check = true;
                                }
                                if ui.button(lang.btn_open_releases()).outline().clicked() {
                                    open_url(RELEASES_URL);
                                }
                            });
                        }
                        UpdateUiState::Checking => {
                            ui.row().gap(8).items_center().children(|ui| {
                                ui.spinner();
                                ui.text(lang.btn_checking()).text_sm().muted();
                            });
                        }
                        UpdateUiState::UpToDate(ver) => {
                            ui.badge(lang.update_up_to_date(ver)).success();
                            ui.row().gap(8).items_center().children(|ui| {
                                if ui
                                    .button(lang.btn_check_update())
                                    .icon(IconName::Refresh)
                                    .outline()
                                    .clicked()
                                {
                                    trigger_check = true;
                                }
                                if ui.button(lang.btn_open_releases()).ghost().clicked() {
                                    open_url(RELEASES_URL);
                                }
                            });
                        }
                        UpdateUiState::Available(info) => {
                            let info_clone = info.clone();
                            ui.badge(lang.update_available(&info.version)).primary();
                            if !info.notes.is_empty() {
                                ui.text(&info.notes).text_sm().muted();
                            }
                            ui.row().gap(8).items_center().children(|ui| {
                                if info.asset_url.is_some()
                                    && ui
                                        .button(lang.btn_download_installer())
                                        .icon(IconName::Download)
                                        .primary()
                                        .clicked()
                                {
                                    trigger_download = Some(info_clone.clone());
                                }
                                if ui.button(lang.btn_open_releases()).outline().clicked() {
                                    open_url(&info_clone.html_url);
                                }
                            });
                        }
                        UpdateUiState::Downloading(info) => {
                            ui.row().gap(8).items_center().children(|ui| {
                                ui.spinner();
                                ui.text(format_args!(
                                    "{} ({})",
                                    lang.btn_downloading(),
                                    info.asset_name.as_deref().unwrap_or(&info.tag)
                                ))
                                .text_sm()
                                .muted();
                            });
                        }
                        UpdateUiState::Downloaded(path) => {
                            let path_clone = path.clone();
                            let p_str = path.display().to_string();
                            ui.badge(lang.update_downloaded(&p_str)).success();
                            ui.row().gap(8).items_center().children(|ui| {
                                if ui
                                    .button(lang.btn_reveal_download())
                                    .icon(IconName::History)
                                    .primary()
                                    .clicked()
                                {
                                    reveal_path(&path_clone);
                                }
                                if ui
                                    .button(lang.btn_check_update())
                                    .icon(IconName::Refresh)
                                    .outline()
                                    .clicked()
                                {
                                    trigger_check = true;
                                }
                            });
                        }
                        UpdateUiState::Error(err) => {
                            ui.text(lang.update_failed(err)).text_sm().muted();
                            ui.row().gap(8).items_center().children(|ui| {
                                if ui
                                    .button(lang.btn_check_update())
                                    .icon(IconName::Refresh)
                                    .outline()
                                    .clicked()
                                {
                                    trigger_check = true;
                                }
                                if ui.button(lang.btn_open_releases()).ghost().clicked() {
                                    open_url(RELEASES_URL);
                                }
                            });
                        }
                    }

                    if trigger_check {
                        self.update_state = UpdateUiState::Checking;
                        self.update_rx = Some(spawn_check_update(ui.waker()));
                    } else if let Some(info) = trigger_download
                        && let (Some(url), Some(name)) =
                            (info.asset_url.clone(), info.asset_name.clone())
                    {
                        let dest = self.storage.config_root().join("updates").join(&name);
                        self.update_state = UpdateUiState::Downloading(info);
                        self.update_rx = Some(spawn_download_asset(url, dest, ui.waker()));
                    }
                });

                // Right: About & User Rights Card
                ui.card().gap(8).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        let accent = ui.theme().accent;
                        ui.icon(IconName::Info).size(16).text_color(accent);
                        ui.heading(lang.about_card_title());
                        ui.spacer();
                        ui.badge("MIT License");
                    });

                    ui.text(format_args!(
                        "{} · {}",
                        lang.current_version_label(CURRENT_VERSION),
                        lang.about_tagline()
                    ))
                    .text_sm();

                    for item in lang.about_rights_items() {
                        ui.text(item).text_sm().muted();
                    }

                    ui.row().gap(8).items_center().children(|ui| {
                        if ui
                            .button(lang.btn_github_repo())
                            .icon(IconName::ArrowUpRight)
                            .small()
                            .outline()
                            .clicked()
                        {
                            open_url(REPO_URL);
                        }
                        if ui
                            .button(lang.btn_open_releases())
                            .icon(IconName::Download)
                            .small()
                            .ghost()
                            .clicked()
                        {
                            open_url(RELEASES_URL);
                        }
                    });
                });
            });

        if settings_changed {
            self.save_settings();
        }
        if std::mem::take(&mut self.pending_retheme) {
            let (light, dark) = Self::build_themes(&self.settings);
            ui.set_themes(light, dark);
            self.rebuild_tray_menu();
        }
        if std::mem::take(&mut self.pending_relocale) {
            let next_lang = self.settings.language;
            ui.set_locale(next_lang.cpui_locale());
            ui.set_title(next_lang.window_title());
            self.rebuild_tray_menu();
        }
    }
}

impl App for DaziApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.column().fill().children(|ui| {
            self.render_header(ui);
            ui.separator();

            ui.scroll()
                .fill()
                .p(20)
                .gap(16)
                .children(|ui| match self.tab {
                    Tab::Overview => self.render_overview(ui),
                    Tab::Keyboard => self.render_keyboard_tab(ui),
                    Tab::Shortcuts => self.render_shortcuts_tab(ui),
                    Tab::Year => self.render_year_tab(ui),
                    Tab::Settings => self.render_settings_tab(ui),
                });
        });
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        self.flush_now();
        if !self.settings.close_to_tray || !self.tray_available {
            self.pending_quit_from_close = true;
        }
        true
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        let waker = app.waker();
        self.hook.set_waker(waker.clone());

        if let Some(ref instance) = self.instance {
            instance.wake_with(waker.clone());
        }

        if !self.initialized {
            self.initialized = true;
            let icon = app_icon(self.settings.palette.accent_hex(), self.hook.is_paused());
            match Tray::new(APP_ID, &icon) {
                Ok(tray) => {
                    tray.wake_with(waker.clone());
                    self.tray = Some(tray);
                    self.tray_available = true;
                    self.rebuild_tray_menu();
                }
                Err(_) => {
                    self.tray_available = false;
                }
            }

            self.sync_global_shortcut(Some(waker.clone()));
            self.notifications = Notifications::new("Dazi", waker.clone()).ok();

            if !self.start_silent || !self.tray_available {
                app.open_window(Window::MAIN, self.main_window_options());
            }
        }

        // Handle midnight rollover: if user was viewing "today", advance automatically.
        let now_today = Local::now().date_naive();
        if now_today != self.last_known_today {
            if self.selected_date == self.last_known_today {
                self.selected_date = now_today;
                self.selected_year = now_today.year();
            }
            self.last_known_today = now_today;
        }

        // Drain incoming keyboard events from the background hook thread, applying app blacklist.
        let mut received = 0usize;
        let track_apps = self.settings.track_apps;
        while let Ok(ev) = self.hook.rx.try_recv() {
            if is_app_ignored(ev.app_name.as_deref(), &self.settings.ignored_apps) {
                continue;
            }
            self.store.record_now(&ev, track_apps);
            received += 1;
        }

        // Feature 6: Continuous typing session tracking & gentle wrist-rest notification.
        let now_inst = Instant::now();
        if received > 0 {
            let idle_break = self
                .last_key_at
                .is_none_or(|prev| now_inst.duration_since(prev) >= Duration::from_secs(5 * 60));
            if idle_break {
                self.session_start = Some(now_inst);
            }
            self.last_key_at = Some(now_inst);
        } else if let Some(last) = self.last_key_at
            && now_inst.duration_since(last) >= Duration::from_secs(5 * 60)
        {
            self.session_start = None;
        }

        if self.settings.rest_reminder_enabled
            && let Some(start) = self.session_start
        {
            let threshold = Duration::from_secs(u64::from(self.settings.rest_reminder_mins.max(15)) * 60);
            if now_inst.duration_since(start) >= threshold {
                if let Some(ref notif) = self.notifications {
                    let lang = self.settings.language;
                    let n = Notification::new(lang.rest_notify_title())
                        .body(lang.rest_notify_body(self.settings.rest_reminder_mins))
                        .silent(true);
                    let _ = notif.send("wrist-rest", n);
                }
                // Reset session timer so the next reminder waits a full interval.
                self.session_start = Some(now_inst);
            }
        }

        // Bring window forward if user clicked our notification.
        if let Some(ref notif) = self.notifications
            && !notif.clicked().is_empty()
        {
            if app.windows().contains(&Window::MAIN) {
                app.focus_window(Window::MAIN);
            } else {
                app.open_window(Window::MAIN, self.main_window_options());
            }
        }

        // Poll manual update check / download result if active.
        if let Some(ref rx) = self.update_rx
            && let Ok(outcome) = rx.try_recv()
        {
            self.update_rx = None;
            self.update_state = match outcome {
                UpdateOutcome::UpToDate { latest } => UpdateUiState::UpToDate(latest),
                UpdateOutcome::Available(info) => UpdateUiState::Available(info),
                UpdateOutcome::Downloaded(path) => UpdateUiState::Downloaded(path),
                UpdateOutcome::Error(err) => UpdateUiState::Error(err),
            };
        }

        // Handle macOS Dock reopen or second-launch activation.
        let mut open_requested = app.reopened();
        let mut activation_token: Option<String> = None;
        if let Some(ref instance) = self.instance {
            for act in instance.activations() {
                open_requested = true;
                if let Some(tok) = act.activation_token() {
                    activation_token = Some(tok.to_owned());
                }
            }
        }
        if open_requested {
            if app.windows().contains(&Window::MAIN) {
                app.focus_window_with_token(Window::MAIN, activation_token.as_deref());
            } else {
                app.open_window(Window::MAIN, self.main_window_options());
            }
        }

        // Handle Global Shortcut (Ctrl+Alt+K): toggle dashboard window.
        let mut hotkey_pressed = false;
        if let Some(ref gs) = self.shortcuts {
            for ev in gs.events() {
                if let ShortcutEvent::Pressed(_) = ev {
                    hotkey_pressed = true;
                }
            }
        }
        if hotkey_pressed {
            if app.is_window_visible(Window::MAIN) && !app.is_window_minimized(Window::MAIN) {
                self.flush_now();
                app.close_window(Window::MAIN);
            } else if app.windows().contains(&Window::MAIN) {
                app.focus_window(Window::MAIN);
            } else {
                app.open_window(Window::MAIN, self.main_window_options());
            }
        }

        // Handle Tray icon clicks & menu items.
        let tray_events: Vec<TrayEvent> = self.tray.iter().flat_map(Tray::events).collect();
        for ev in tray_events {
            match ev {
                TrayEvent::Clicked => {
                    if app.is_window_visible(Window::MAIN) && !app.is_window_minimized(Window::MAIN)
                    {
                        self.flush_now();
                        app.close_window(Window::MAIN);
                    } else if app.windows().contains(&Window::MAIN) {
                        app.focus_window(Window::MAIN);
                    } else {
                        app.open_window(Window::MAIN, self.main_window_options());
                    }
                }
                TrayEvent::Menu(id) if id == "open" => {
                    if app.windows().contains(&Window::MAIN) {
                        app.focus_window(Window::MAIN);
                    } else {
                        app.open_window(Window::MAIN, self.main_window_options());
                    }
                }
                TrayEvent::Menu(id) if id == "toggle_pause" => {
                    self.toggle_pause();
                }
                TrayEvent::Menu(id) if id == "quit" => {
                    self.flush_now();
                    app.quit();
                    return;
                }
                _ => {}
            }
        }

        // Update tray tooltip at most every 5 seconds when today's total changed.
        if self.tray.is_some() && self.last_tray_update.elapsed() >= Duration::from_secs(5) {
            let today_total = self.store.day_count(Local::now().date_naive());
            let paused = self.hook.is_paused();
            if today_total != self.last_tray_total || paused != self.last_tray_paused {
                self.last_tray_total = today_total;
                self.last_tray_paused = paused;
                self.last_tray_update = Instant::now();
                if let Some(ref tray) = self.tray {
                    tray.set_tooltip(&self.settings.language.tray_tooltip(paused, today_total));
                }
            }
        }

        // Periodic auto-save every 30 seconds (or immediately after large bursts).
        if !self.store.dirty_years.is_empty()
            && (self.last_flush.elapsed() >= Duration::from_secs(30) || received >= 200)
        {
            self.flush_now();
        }

        // Quit cleanly if user disabled close-to-tray (or system has no tray area) and closed the window.
        if (self.pending_quit_from_close || !self.tray_available) && app.windows().is_empty() {
            self.flush_now();
            app.quit();
        }
    }
}

impl Drop for DaziApp {
    fn drop(&mut self) {
        self.flush_now();
    }
}

fn kpi_stat(ui: &mut Ui<'_>, label: &str, value: impl Display, unit: Option<&str>) {
    ui.column().gap(4).children(|ui| {
        if !label.is_empty() {
            ui.text(label).text_sm().muted();
        }
        ui.row().gap(6).items_baseline().children(|ui| {
            ui.text(value).text_size(24).font_bold();
            if let Some(u) = unit {
                ui.text(u).text_sm().muted();
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::KeyEvent;

    fn write_bmp(path: &std::path::Path, width: u32, height: u32, pixels: &[u32]) {
        let row_bytes = width * 4;
        let pixel_bytes = row_bytes * height;
        let file_size = 54 + pixel_bytes;
        let mut buf = Vec::with_capacity(file_size as usize);
        buf.extend_from_slice(b"BM");
        buf.extend_from_slice(&file_size.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&54u32.to_le_bytes());
        buf.extend_from_slice(&40u32.to_le_bytes());
        buf.extend_from_slice(&(width as i32).to_le_bytes());
        buf.extend_from_slice(&(-(height as i32)).to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&32u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&pixel_bytes.to_le_bytes());
        buf.extend_from_slice(&2835u32.to_le_bytes());
        buf.extend_from_slice(&2835u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        for &px in pixels {
            buf.extend_from_slice(&px.to_le_bytes());
        }
        let _ = std::fs::write(path, buf);
    }

    fn build_demo_store() -> StatsStore {
        let mut store = StatsStore::new(std::collections::BTreeMap::new());
        let today = Local::now().date_naive();
        let weighted_keys = [
            "Space", "E", "T", "A", "O", "I", "N", "S", "R", "H", "L", "D", "C", "U", "M",
            "Backspace", "Enter", "LShift", "LCtrl", "P", "G", "W", "Y", "B", "V", "K", "1", "2",
            "3", ".", ",", ";",
        ];
        let shortcuts = [
            "Ctrl+C",
            "Ctrl+V",
            "Ctrl+Z",
            "Ctrl+S",
            "Alt+Tab",
            "Ctrl+F",
            "Ctrl+A",
            "Ctrl+Shift+P",
            "Ctrl+W",
        ];
        let apps = ["Code.exe", "chrome.exe", "WeChat.exe", "WindowsTerminal.exe", "Notion.exe"];

        for day_back in 0..160u64 {
            let Some(d) = today.checked_sub_days(chrono::Days::new(day_back)) else {
                continue;
            };
            // Create realistic varying daily intensity with occasional rest days.
            let hash = (day_back.wrapping_mul(2654435761) >> 16) as usize;
            if day_back > 14 && hash % 7 == 0 {
                continue;
            }
            let hits = if day_back == 0 {
                4320
            } else {
                800 + (hash % 5200)
            };
            // Distribute hits across realistic daytime hours (9..23)
            let sample_steps = (hits / 12).max(20);
            for i in 0..sample_steps {
                let k_idx = (i * 5 + hash + (i % 7)) % weighted_keys.len();
                let key_id = weighted_keys[k_idx];
                let sc = if i % 19 == 0 {
                    Some(shortcuts[(i + hash) % shortcuts.len()].to_owned())
                } else {
                    None
                };
                let app_name = Some(apps[(i / 11 + hash) % apps.len()].to_owned());
                // Bell-like workday hours: 9..12, 14..18, 20..22
                let hour = match (i + hash) % 10 {
                    0 => 9,
                    1 | 2 => 10,
                    3 => 11,
                    4 | 5 => 14,
                    6 => 15,
                    7 => 16,
                    8 => 20,
                    _ => 21,
                };
                let minute = (hour * 60 + (i * 7 + hash) % 60) as u16;
                for _ in 0..12 {
                    store.record_at(
                        d,
                        hour,
                        minute,
                        &KeyEvent {
                            key_id,
                            shortcut: None,
                            app_name: app_name.clone(),
                        },
                        true,
                    );
                }
                if sc.is_some() {
                    store.record_at(
                        d,
                        hour,
                        minute,
                        &KeyEvent {
                            key_id,
                            shortcut: sc,
                            app_name,
                        },
                        true,
                    );
                }
            }
        }
        store
    }

    #[test]
    fn render_all_tabs_and_languages_offscreen() {
        let store = build_demo_store();
        let dump_dir = std::env::var_os("DAZI_DUMP_DIR").map(std::path::PathBuf::from);
        if let Some(ref dir) = dump_dir {
            let _ = std::fs::create_dir_all(dir);
        }

        // Render showcase screenshots at crisp 2x scale when dumping, 1x for fast normal unit tests
        let scale = if dump_dir.is_some() { 2.0 } else { 1.0 };

        let specs = [
            (Language::Zh, false, Tab::Overview, "zh_overview_light"),
            (Language::Zh, true, Tab::Overview, "zh_overview_dark"),
            (Language::Zh, true, Tab::Keyboard, "zh_keyboard_dark"),
            (Language::Zh, false, Tab::Shortcuts, "zh_shortcuts_light"),
            (Language::Zh, false, Tab::Year, "zh_year_light"),
            (Language::Zh, false, Tab::Settings, "zh_settings_light"),
            (Language::En, false, Tab::Overview, "en_overview_light"),
            (Language::En, true, Tab::Keyboard, "en_keyboard_dark"),
            (Language::Ja, false, Tab::Settings, "ja_settings_light"),
            (Language::Ko, false, Tab::Settings, "ko_settings_light"),
        ];

        for (lang, dark_mode, tab, name) in specs {
            let mut settings = AppSettings::default();
            settings.language = lang;
            let (light, dark) = DaziApp::build_themes(&settings);
            let theme = if dark_mode { dark } else { light };
            let (_, rx) = std::sync::mpsc::channel();
            let hook = crate::hook::HookHandle::new_dummy(rx);
            let mut app = DaziApp::new(Storage::new(), StatsStore::new(store.years.clone()), settings, hook, None, false);
            app.tab = tab;

            let mut target = cpui::Offscreen::new(980.0, 720.0, scale).expect("offscreen");
            let mut ctx = cpui::Context::new(theme);
            ctx.set_locale(lang.cpui_locale());
            ctx.frame(&mut target, &mut app);
            ctx.frame(&mut target, &mut app);
            let snap = target.snapshot();
            assert_eq!(snap.width, (980.0 * scale) as u32);
            if let Some(ref dir) = dump_dir {
                write_bmp(&dir.join(format!("{name}.bmp")), snap.width, snap.height, &snap.pixels);
            }
        }

        // Also test annual poster PNG export end-to-end!
        if let Some(ref dir) = dump_dir {
            let settings = AppSettings::default();
            let (_, dark) = DaziApp::build_themes(&settings);
            let poster_path = dir.join("zh_poster_dark.png");
            export_annual_poster_png(
                &store,
                Local::now().date_naive().year(),
                settings.palette,
                Language::Zh,
                settings.daily_goal,
                dark,
                poster_path.clone(),
            )
            .expect("export annual poster PNG");
            assert!(poster_path.exists());
        }
    }
}
