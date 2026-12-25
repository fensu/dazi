//! Core data structures, aggregation, and annual statistics computation.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::keys::{Hand, KeyCategory, categorize_key, key_hand};

/// Raw keystroke event emitted by the global keyboard listener thread.
#[derive(Debug, Clone)]
pub struct KeyEvent {
    pub key_id: &'static str,
    pub shortcut: Option<String>,
    pub app_name: Option<String>,
}

/// Statistics for a single calendar day.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DayRecord {
    pub total: u64,
    #[serde(default)]
    pub hourly: [u64; 24],
    /// Number of distinct active typing minutes within each hour (0..=60).
    #[serde(default)]
    pub hourly_active_mins: [u8; 24],
    /// Minute of day (0..1440) of the first keystroke.
    #[serde(default)]
    pub first_minute: Option<u16>,
    /// Minute of day (0..1440) of the last keystroke.
    #[serde(default)]
    pub last_minute: Option<u16>,
    /// Peak keystrokes recorded within any single minute of the day.
    #[serde(default)]
    pub peak_kpm: u32,
    #[serde(default)]
    pub keys: BTreeMap<String, u64>,
    #[serde(default)]
    pub shortcuts: BTreeMap<String, u64>,
    #[serde(default)]
    pub apps: BTreeMap<String, u64>,

    /// Runtime-only counter for current minute's KPM tracking.
    #[serde(skip)]
    current_minute_hits: u32,
}

impl DayRecord {
    pub fn record(&mut self, hour: usize, minute_of_day: u16, event: &KeyEvent, track_apps: bool) {
        self.total += 1;
        if hour < 24 {
            self.hourly[hour] += 1;
        }

        if self.first_minute.is_none() {
            self.first_minute = Some(minute_of_day);
        }

        if self.last_minute == Some(minute_of_day) {
            self.current_minute_hits = self.current_minute_hits.saturating_add(1);
        } else {
            // New active minute!
            if hour < 24 && self.hourly_active_mins[hour] < 60 {
                self.hourly_active_mins[hour] += 1;
            }
            self.last_minute = Some(minute_of_day);
            self.current_minute_hits = 1;
        }

        if self.current_minute_hits > self.peak_kpm {
            self.peak_kpm = self.current_minute_hits;
        }

        *self.keys.entry(event.key_id.to_owned()).or_insert(0) += 1;

        if let Some(ref sc) = event.shortcut {
            *self.shortcuts.entry(sc.clone()).or_insert(0) += 1;
        }

        if track_apps
            && let Some(ref app) = event.app_name
            && !app.is_empty()
        {
            *self.apps.entry(app.clone()).or_insert(0) += 1;
        }
    }

    pub fn active_minutes(&self) -> u32 {
        self.hourly_active_mins.iter().map(|&m| u32::from(m)).sum()
    }

    pub fn peak_hour(&self) -> Option<(usize, u64)> {
        self.hourly
            .iter()
            .enumerate()
            .filter(|&(_, &c)| c > 0)
            .max_by_key(|&(_, &c)| c)
            .map(|(h, &c)| (h, c))
    }
}

/// One year of daily records, persisted to `<year>.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearData {
    pub year: i32,
    #[serde(default)]
    pub days: BTreeMap<String, DayRecord>,
}

impl YearData {
    pub fn new(year: i32) -> Self {
        Self {
            year,
            days: BTreeMap::new(),
        }
    }
}

/// Appearance preference persisted in `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Color palette for accent and heatmap intensity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HeatmapPalette {
    #[default]
    Emerald,
    Ocean,
    Amber,
    Violet,
}

impl HeatmapPalette {
    pub fn accent_hex(self) -> u32 {
        match self {
            HeatmapPalette::Emerald => 0x16a34a,
            HeatmapPalette::Ocean => 0x2563eb,
            HeatmapPalette::Amber => 0xd97706,
            HeatmapPalette::Violet => 0x7c3aed,
        }
    }

    /// Four non-zero intensity colors (L1..L4) tuned for light or dark background.
    pub fn levels(self, dark: bool) -> [u32; 4] {
        match (self, dark) {
            (HeatmapPalette::Emerald, false) => [0x9be9a8, 0x40c463, 0x30a14e, 0x216e39],
            (HeatmapPalette::Emerald, true) => [0x0e4429, 0x006d32, 0x26a641, 0x39d353],
            (HeatmapPalette::Ocean, false) => [0xbfdbfe, 0x60a5fa, 0x2563eb, 0x1e40af],
            (HeatmapPalette::Ocean, true) => [0x172554, 0x1d4ed8, 0x3b82f6, 0x93c5fd],
            (HeatmapPalette::Amber, false) => [0xfde68a, 0xfbbf24, 0xd97706, 0x92400e],
            (HeatmapPalette::Amber, true) => [0x451a03, 0x92400e, 0xd97706, 0xfbbf24],
            (HeatmapPalette::Violet, false) => [0xddd6fe, 0xa78bfa, 0x7c3aed, 0x5b21b6],
            (HeatmapPalette::Violet, true) => [0x2e1065, 0x5b21b6, 0x8b5cf6, 0xc4b5fd],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub palette: HeatmapPalette,
    #[serde(default = "default_true")]
    pub track_apps: bool,
    #[serde(default = "default_true")]
    pub enable_global_shortcut: bool,
    #[serde(default = "default_daily_goal")]
    pub daily_goal: u64,
}

fn default_true() -> bool {
    true
}

fn default_daily_goal() -> u64 {
    5000
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::detect_system(),
            theme_mode: ThemeMode::System,
            palette: HeatmapPalette::Emerald,
            track_apps: true,
            enable_global_shortcut: true,
            daily_goal: 5000,
        }
    }
}

/// Aggregated key, shortcut, and app statistics over a date range (single day, 7 days, month, year).
#[derive(Debug, Clone, Default)]
pub struct AggregatedStats {
    pub total: u64,
    pub active_days: u32,
    pub active_minutes: u32,
    pub hourly: [u64; 24],
    pub keys: BTreeMap<String, u64>,
    pub shortcuts: BTreeMap<String, u64>,
    pub apps: BTreeMap<String, u64>,
    pub left_hand: u64,
    pub right_hand: u64,
    pub thumb: u64,
    pub categories: [u64; 6],
}

impl AggregatedStats {
    pub fn category_index(cat: KeyCategory) -> usize {
        match cat {
            KeyCategory::Letter => 0,
            KeyCategory::Digit => 1,
            KeyCategory::EditNav => 2,
            KeyCategory::Modifier => 3,
            KeyCategory::Symbol => 4,
            KeyCategory::Function => 5,
        }
    }

    pub fn add_day(&mut self, day: &DayRecord) {
        if day.total == 0 {
            return;
        }
        self.total += day.total;
        self.active_days += 1;
        self.active_minutes += day.active_minutes();
        for h in 0..24 {
            self.hourly[h] += day.hourly[h];
        }
        for (k, &v) in &day.keys {
            *self.keys.entry(k.clone()).or_insert(0) += v;
            let idx = Self::category_index(categorize_key(k));
            self.categories[idx] += v;
            match key_hand(k) {
                Hand::Left => self.left_hand += v,
                Hand::Right => self.right_hand += v,
                Hand::Thumb => self.thumb += v,
                Hand::Other => {}
            }
        }
        for (k, &v) in &day.shortcuts {
            *self.shortcuts.entry(k.clone()).or_insert(0) += v;
        }
        for (k, &v) in &day.apps {
            *self.apps.entry(k.clone()).or_insert(0) += v;
        }
    }

    pub fn top_keys(&self, limit: usize) -> Vec<(&str, u64)> {
        let mut items: Vec<_> = self.keys.iter().map(|(k, &v)| (k.as_str(), v)).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        items.truncate(limit);
        items
    }

    pub fn top_shortcuts(&self, limit: usize) -> Vec<(&str, u64)> {
        let mut items: Vec<_> = self.shortcuts.iter().map(|(k, &v)| (k.as_str(), v)).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        items.truncate(limit);
        items
    }

    pub fn top_apps(&self, limit: usize) -> Vec<(&str, u64)> {
        let mut items: Vec<_> = self.apps.iter().map(|(k, &v)| (k.as_str(), v)).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        items.truncate(limit);
        items
    }
}

/// Annual overview metrics for the Year in Review tab and heatmap header.
#[derive(Debug, Clone, Default)]
pub struct YearSummary {
    pub total: u64,
    pub active_days: u32,
    pub total_active_minutes: u32,
    pub daily_avg: u64,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub peak_day: Option<(NaiveDate, u64)>,
    pub peak_hour: Option<(usize, u64)>,
    pub peak_kpm: u32,
    pub monthly_totals: [u64; 12],
    /// Mon = 0 .. Sun = 6
    pub weekday_totals: [u64; 7],
    pub hourly_totals: [u64; 24],
    pub max_day_count: u64,
}

/// In-memory store across all loaded years.
pub struct StatsStore {
    pub years: BTreeMap<i32, YearData>,
    pub dirty_years: BTreeSet<i32>,
    /// Rolling 60-second timestamps for live typing speed (KPM).
    recent_hits: VecDeque<Instant>,
}

impl StatsStore {
    pub fn new(years: BTreeMap<i32, YearData>) -> Self {
        Self {
            years,
            dirty_years: BTreeSet::new(),
            recent_hits: VecDeque::new(),
        }
    }

    pub fn record_now(&mut self, event: &KeyEvent, track_apps: bool) -> NaiveDate {
        let now = Local::now();
        let date = now.date_naive();
        let hour = now.hour() as usize;
        let minute_of_day = (now.hour() * 60 + now.minute()) as u16;
        self.record_at(date, hour, minute_of_day, event, track_apps);

        let inst = Instant::now();
        self.recent_hits.push_back(inst);
        self.prune_recent(inst);
        date
    }

    pub fn record_at(
        &mut self,
        date: NaiveDate,
        hour: usize,
        minute_of_day: u16,
        event: &KeyEvent,
        track_apps: bool,
    ) {
        let year = date.year();
        let key = date_key(date);
        let year_data = self
            .years
            .entry(year)
            .or_insert_with(|| YearData::new(year));
        let day = year_data.days.entry(key).or_default();
        day.record(hour, minute_of_day, event, track_apps);
        self.dirty_years.insert(year);
    }

    fn prune_recent(&mut self, now: Instant) {
        let cutoff = Duration::from_secs(60);
        while let Some(&front) = self.recent_hits.front() {
            if now.duration_since(front) > cutoff {
                self.recent_hits.pop_front();
            } else {
                break;
            }
        }
    }

    /// Current live keystrokes in the last 60 seconds.
    pub fn live_kpm(&mut self) -> u32 {
        self.prune_recent(Instant::now());
        self.recent_hits.len() as u32
    }

    pub fn day(&self, date: NaiveDate) -> Option<&DayRecord> {
        let key = date_key(date);
        self.years.get(&date.year())?.days.get(&key)
    }

    pub fn day_count(&self, date: NaiveDate) -> u64 {
        self.day(date).map_or(0, |d| d.total)
    }

    pub fn aggregate_day(&self, date: NaiveDate) -> AggregatedStats {
        let mut agg = AggregatedStats::default();
        if let Some(d) = self.day(date) {
            agg.add_day(d);
        }
        agg
    }

    pub fn aggregate_last_n_days(&self, end: NaiveDate, days: i64) -> AggregatedStats {
        let mut agg = AggregatedStats::default();
        for offset in 0..days {
            if let Some(d) = end.checked_sub_days(chrono::Days::new(offset as u64))
                && let Some(rec) = self.day(d)
            {
                agg.add_day(rec);
            }
        }
        agg
    }

    pub fn aggregate_year(&self, year: i32) -> AggregatedStats {
        let mut agg = AggregatedStats::default();
        if let Some(yd) = self.years.get(&year) {
            for rec in yd.days.values() {
                agg.add_day(rec);
            }
        }
        agg
    }

    pub fn year_summary(&self, year: i32, today: NaiveDate) -> YearSummary {
        let mut summary = YearSummary::default();

        let Some(start) = NaiveDate::from_ymd_opt(year, 1, 1) else {
            return summary;
        };
        let Some(end) = NaiveDate::from_ymd_opt(year, 12, 31) else {
            return summary;
        };

        let mut running_streak = 0u32;
        let mut date = start;
        while date <= end {
            if let Some(rec) = self.day(date)
                && rec.total > 0
            {
                summary.total += rec.total;
                summary.active_days += 1;
                summary.total_active_minutes += rec.active_minutes();
                summary.peak_kpm = summary.peak_kpm.max(rec.peak_kpm);
                summary.max_day_count = summary.max_day_count.max(rec.total);
                summary.monthly_totals[(date.month() - 1) as usize] += rec.total;
                summary.weekday_totals[date.weekday().num_days_from_monday() as usize] += rec.total;
                for h in 0..24 {
                    summary.hourly_totals[h] += rec.hourly[h];
                }
                if summary.peak_day.is_none_or(|(_, c)| rec.total > c) {
                    summary.peak_day = Some((date, rec.total));
                }
                running_streak += 1;
                summary.longest_streak = summary.longest_streak.max(running_streak);
            } else {
                running_streak = 0;
            }
            let Some(next) = date.succ_opt() else {
                break;
            };
            date = next;
        }

        if summary.active_days > 0 {
            summary.daily_avg = summary.total / u64::from(summary.active_days);
        }

        summary.peak_hour = summary
            .hourly_totals
            .iter()
            .enumerate()
            .filter(|&(_, &c)| c > 0)
            .max_by_key(|&(_, &c)| c)
            .map(|(h, &c)| (h, c));

        // Compute current active streak ending at `today` (or yesterday if today is still 0).
        let mut cur_date = if self.day_count(today) > 0 {
            today
        } else {
            today.pred_opt().unwrap_or(today)
        };
        let mut streak = 0u32;
        while self.day_count(cur_date) > 0 {
            streak += 1;
            match cur_date.pred_opt() {
                Some(prev) => cur_date = prev,
                None => break,
            }
        }
        summary.current_streak = streak;

        summary
    }
}

pub fn date_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn format_number(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn format_minute_of_day(minute: u16) -> String {
    let h = (minute / 60).min(23);
    let m = minute % 60;
    format!("{h:02}:{m:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_and_summarize() {
        let mut store = StatsStore::new(BTreeMap::new());
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let ev = KeyEvent {
            key_id: "C",
            shortcut: Some("Ctrl+C".into()),
            app_name: Some("Code.exe".into()),
        };
        store.record_at(d1, 10, 615, &ev, true);
        store.record_at(d2, 14, 845, &ev, true);
        store.record_at(d2, 14, 845, &ev, true);
        store.record_at(d2, 14, 846, &ev, true);

        let rec = store.day(d2).unwrap();
        assert_eq!(rec.total, 3);
        assert_eq!(rec.hourly[14], 3);
        assert_eq!(rec.active_minutes(), 2);
        assert_eq!(rec.peak_kpm, 2);
        assert_eq!(rec.shortcuts.get("Ctrl+C"), Some(&3));

        let summary = store.year_summary(2026, d2);
        assert_eq!(summary.total, 4);
        assert_eq!(summary.active_days, 2);
        assert_eq!(summary.longest_streak, 2);
        assert_eq!(summary.current_streak, 2);
        assert_eq!(summary.peak_day, Some((d2, 3)));
    }
}
