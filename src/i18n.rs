//! Multi-language i18n support: Simplified Chinese, English, Japanese, and Korean.

use chrono::{Datelike, NaiveDate};
use cpui::Locale;
use serde::{Deserialize, Serialize};

use crate::keys::KeyCategory;
use crate::model::{HeatmapPalette, ThemeMode, format_number};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Zh,
    En,
    Ja,
    Ko,
}

impl Default for Language {
    fn default() -> Self {
        Self::detect_system()
    }
}

impl Language {
    pub const ALL: &[(Language, &str)] = &[
        (Language::Zh, "简体中文"),
        (Language::En, "English"),
        (Language::Ja, "日本語"),
        (Language::Ko, "한국어"),
    ];

    pub fn detect_system() -> Self {
        for tag in cpui::preferred_languages() {
            let lower = tag.to_ascii_lowercase();
            if lower.starts_with("zh") {
                return Language::Zh;
            }
            if lower.starts_with("ja") {
                return Language::Ja;
            }
            if lower.starts_with("ko") {
                return Language::Ko;
            }
            if lower.starts_with("en") {
                return Language::En;
            }
        }
        Language::Zh
    }

    pub fn cpui_locale(self) -> Locale {
        match self {
            Language::Zh => Locale::zh_cn(),
            Language::En => Locale::en(),
            Language::Ja => Locale::ja(),
            Language::Ko => Locale::ko(),
        }
    }

    // ---- Brand & Window ----

    pub fn app_name(self) -> &'static str {
        match self {
            Language::Zh => "打字记",
            Language::En => "Dazi",
            Language::Ja => "打字記",
            Language::Ko => "다지",
        }
    }

    pub fn window_title(self) -> &'static str {
        match self {
            Language::Zh => "打字记 · 每日键盘统计",
            Language::En => "Dazi · Daily Keystroke Tracker",
            Language::Ja => "打字記 · 毎日のタイピング統計",
            Language::Ko => "다지 · 일일 키보드 통계",
        }
    }

    // ---- Header & Status ----

    pub fn status_recording(self) -> &'static str {
        match self {
            Language::Zh => "静默记录中",
            Language::En => "Recording",
            Language::Ja => "記録中",
            Language::Ko => "기록 중",
        }
    }

    pub fn status_paused(self) -> &'static str {
        match self {
            Language::Zh => "已暂停",
            Language::En => "Paused",
            Language::Ja => "一時停止",
            Language::Ko => "일시정지",
        }
    }

    pub fn status_live_kpm(self, kpm: u32) -> String {
        match self {
            Language::Zh => format!("记录中 · {kpm}/分"),
            Language::En => format!("Live · {kpm}/min"),
            Language::Ja => format!("記録中 · {kpm}/分"),
            Language::Ko => format!("기록 중 · {kpm}/분"),
        }
    }

    pub fn btn_pause(self) -> &'static str {
        match self {
            Language::Zh => "暂停",
            Language::En => "Pause",
            Language::Ja => "一時停止",
            Language::Ko => "일시정지",
        }
    }

    pub fn btn_resume(self) -> &'static str {
        match self {
            Language::Zh => "恢复",
            Language::En => "Resume",
            Language::Ja => "再開",
            Language::Ko => "재개",
        }
    }

    pub fn tooltip_to_light(self) -> &'static str {
        match self {
            Language::Zh => "切换到浅色模式",
            Language::En => "Switch to Light Mode",
            Language::Ja => "ライトモードに切替",
            Language::Ko => "라이트 모드로 전환",
        }
    }

    pub fn tooltip_to_dark(self) -> &'static str {
        match self {
            Language::Zh => "切换到深色模式",
            Language::En => "Switch to Dark Mode",
            Language::Ja => "ダークモードに切替",
            Language::Ko => "다크 모드로 전환",
        }
    }

    // ---- Tabs ----

    pub fn tab_overview(self) -> &'static str {
        match self {
            Language::Zh => "概览",
            Language::En => "Overview",
            Language::Ja => "概要",
            Language::Ko => "개요",
        }
    }

    pub fn tab_keyboard(self) -> &'static str {
        match self {
            Language::Zh => "键盘",
            Language::En => "Keyboard",
            Language::Ja => "キーボード",
            Language::Ko => "키보드",
        }
    }

    pub fn tab_shortcuts(self) -> &'static str {
        match self {
            Language::Zh => "快捷键",
            Language::En => "Shortcuts",
            Language::Ja => "ショートカット",
            Language::Ko => "단축키",
        }
    }

    pub fn tab_year(self) -> &'static str {
        match self {
            Language::Zh => "年度",
            Language::En => "Annual",
            Language::Ja => "年間",
            Language::Ko => "연간",
        }
    }

    pub fn tab_settings(self) -> &'static str {
        match self {
            Language::Zh => "设置",
            Language::En => "Settings",
            Language::Ja => "設定",
            Language::Ko => "설정",
        }
    }

    // ---- Tray ----

    pub fn tray_open(self) -> &'static str {
        match self {
            Language::Zh => "打开统计面板",
            Language::En => "Open Dashboard",
            Language::Ja => "ダッシュボードを開く",
            Language::Ko => "대시보드 열기",
        }
    }

    pub fn tray_pause(self) -> &'static str {
        match self {
            Language::Zh => "暂停记录",
            Language::En => "Pause Recording",
            Language::Ja => "記録を一時停止",
            Language::Ko => "기록 일시정지",
        }
    }

    pub fn tray_resume(self) -> &'static str {
        match self {
            Language::Zh => "恢复记录",
            Language::En => "Resume Recording",
            Language::Ja => "記録を再開",
            Language::Ko => "기록 재개",
        }
    }

    pub fn tray_quit(self) -> &'static str {
        match self {
            Language::Zh => "退出打字记",
            Language::En => "Quit Dazi",
            Language::Ja => "打字記を終了",
            Language::Ko => "다지 종료",
        }
    }

    pub fn tray_tooltip(self, paused: bool, today_count: u64) -> String {
        let status = if paused {
            self.status_paused()
        } else {
            self.status_recording()
        };
        let n = format_number(today_count);
        match self {
            Language::Zh => format!("打字记 ({status}) · 今日 {n} 次"),
            Language::En => format!("Dazi ({status}) · Today: {n} keys"),
            Language::Ja => format!("打字記 ({status}) · 今日 {n} 回"),
            Language::Ko => format!("다지 ({status}) · 오늘 {n}회"),
        }
    }

    // ---- Units & Time ----

    pub fn unit_keys(self) -> &'static str {
        match self {
            Language::Zh => "次",
            Language::En => "keys",
            Language::Ja => "回",
            Language::Ko => "회",
        }
    }

    pub fn unit_days(self) -> &'static str {
        match self {
            Language::Zh => "天",
            Language::En => "days",
            Language::Ja => "日",
            Language::Ko => "일",
        }
    }

    pub fn unit_kpm(self) -> &'static str {
        match self {
            Language::Zh => "键/分",
            Language::En => "KPM",
            Language::Ja => "打/分",
            Language::Ko => "타/분",
        }
    }

    pub fn unit_per_day(self) -> &'static str {
        match self {
            Language::Zh => "次/天",
            Language::En => "/day",
            Language::Ja => "回/日",
            Language::Ko => "회/일",
        }
    }

    pub fn format_duration(self, mins: u32) -> String {
        let h = mins / 60;
        let m = mins % 60;
        match self {
            Language::Zh => {
                if mins == 0 {
                    "0 分钟".into()
                } else if h == 0 {
                    format!("{m} 分钟")
                } else if m == 0 {
                    format!("{h} 小时")
                } else {
                    format!("{h} 小时 {m} 分")
                }
            }
            Language::En => {
                if mins == 0 {
                    "0m".into()
                } else if h == 0 {
                    format!("{m}m")
                } else if m == 0 {
                    format!("{h}h")
                } else {
                    format!("{h}h {m}m")
                }
            }
            Language::Ja => {
                if mins == 0 {
                    "0 分".into()
                } else if h == 0 {
                    format!("{m} 分")
                } else if m == 0 {
                    format!("{h} 時間")
                } else {
                    format!("{h} 時間 {m} 分")
                }
            }
            Language::Ko => {
                if mins == 0 {
                    "0분".into()
                } else if h == 0 {
                    format!("{m}분")
                } else if m == 0 {
                    format!("{h}시간")
                } else {
                    format!("{h}시간 {m}분")
                }
            }
        }
    }

    pub fn weekday_name(self, date: NaiveDate) -> &'static str {
        let idx = date.weekday().num_days_from_monday() as usize;
        self.weekdays()[idx]
    }

    pub fn weekdays(self) -> [&'static str; 7] {
        match self {
            Language::Zh => ["周一", "周二", "周三", "周四", "周五", "周六", "周日"],
            Language::En => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
            Language::Ja => ["月", "火", "水", "木", "金", "土", "日"],
            Language::Ko => ["월", "화", "수", "목", "금", "토", "일"],
        }
    }

    pub fn heatmap_weekday_ticks(self) -> [(usize, &'static str); 4] {
        match self {
            Language::Zh => [(0, "一"), (2, "三"), (4, "五"), (6, "日")],
            Language::En => [(0, "M"), (2, "W"), (4, "F"), (6, "S")],
            Language::Ja => [(0, "月"), (2, "水"), (4, "金"), (6, "日")],
            Language::Ko => [(0, "월"), (2, "수"), (4, "금"), (6, "일")],
        }
    }

    pub fn months(self) -> [&'static str; 12] {
        match self {
            Language::Zh | Language::Ja => [
                "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月",
                "12月",
            ],
            Language::En => [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            Language::Ko => [
                "1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월",
                "12월",
            ],
        }
    }

    // ---- Overview Tab ----

    pub fn kpi_today_keys(self) -> &'static str {
        match self {
            Language::Zh => "今日敲击",
            Language::En => "Today's Keystrokes",
            Language::Ja => "今日の打鍵数",
            Language::Ko => "오늘의 타수",
        }
    }

    pub fn kpi_goal_sub(self, goal: u64, pct: f64) -> String {
        let g = format_number(goal);
        match self {
            Language::Zh => format!("目标 {g} ({pct:.0}%)"),
            Language::En => format!("Goal {g} ({pct:.0}%)"),
            Language::Ja => format!("目標 {g} ({pct:.0}%)"),
            Language::Ko => format!("목표 {g} ({pct:.0}%)"),
        }
    }

    pub fn kpi_active_time(self) -> &'static str {
        match self {
            Language::Zh => "今日活跃时长",
            Language::En => "Active Typing Time",
            Language::Ja => "今日のアクティブ時間",
            Language::Ko => "오늘 활성 시간",
        }
    }

    pub fn kpi_span(self, start: &str, end: &str) -> String {
        match self {
            Language::Zh => format!("时刻 {start} → {end}"),
            Language::En => format!("Span {start} → {end}"),
            Language::Ja => format!("時間帯 {start} → {end}"),
            Language::Ko => format!("시간대 {start} → {end}"),
        }
    }

    pub fn no_records_today(self) -> &'static str {
        match self {
            Language::Zh => "今日尚无记录",
            Language::En => "No activity yet today",
            Language::Ja => "今日の記録はまだありません",
            Language::Ko => "오늘 기록이 아직 없습니다",
        }
    }

    pub fn kpi_streak(self) -> &'static str {
        match self {
            Language::Zh => "连续记录",
            Language::En => "Current Streak",
            Language::Ja => "連続記録",
            Language::Ko => "연속 기록",
        }
    }

    pub fn kpi_streak_sub(self, year: i32, longest: u32, active: u32) -> String {
        match self {
            Language::Zh => format!("{year}年最长连续 {longest} 天 · 活跃 {active} 天"),
            Language::En => format!("{year} best {longest}d · {active} active days"),
            Language::Ja => format!("{year}年最長 {longest} 日 · 活動 {active} 日"),
            Language::Ko => format!("{year}년 최장 {longest}일 · 활동 {active}일"),
        }
    }

    pub fn kpi_peak_kpm(self) -> &'static str {
        match self {
            Language::Zh => "今日峰值速度",
            Language::En => "Peak Speed Today",
            Language::Ja => "今日の最高速度",
            Language::Ko => "오늘 최고 속도",
        }
    }

    pub fn kpi_live_1m(self, kpm: u32) -> String {
        match self {
            Language::Zh => format!("近 1 分钟 {kpm} 键"),
            Language::En => format!("Last 60s: {kpm} keys"),
            Language::Ja => format!("直近1分: {kpm} 打"),
            Language::Ko => format!("최근 1분: {kpm}타"),
        }
    }

    pub fn kpi_busiest_hour(self, hour: usize, count: u64) -> String {
        let c = format_number(count);
        match self {
            Language::Zh => format!("最忙时段 {hour:02}:00 ({c}次)"),
            Language::En => format!("Peak {hour:02}:00 ({c})"),
            Language::Ja => format!("最頻 {hour:02}:00 ({c}回)"),
            Language::Ko => format!("최다 {hour:02}:00 ({c}회)"),
        }
    }

    pub fn kpi_idle(self) -> &'static str {
        match self {
            Language::Zh => "安静待命中",
            Language::En => "Quietly standing by",
            Language::Ja => "静かに待機中",
            Language::Ko => "조용히 대기 중",
        }
    }

    pub fn heatmap_title(self, year: i32) -> String {
        match self {
            Language::Zh => format!("{year} 年每日敲击热力图"),
            Language::En => format!("{year} Daily Keystroke Heatmap"),
            Language::Ja => format!("{year} 年 毎日のタイピングヒートマップ"),
            Language::Ko => format!("{year}년 일일 키보드 히트맵"),
        }
    }

    pub fn year_total_badge(self, total: u64) -> String {
        let n = format_number(total);
        match self {
            Language::Zh => format!("全年 {n} 次"),
            Language::En => format!("{n} keys / yr"),
            Language::Ja => format!("年間 {n} 回"),
            Language::Ko => format!("연간 {n}회"),
        }
    }

    pub fn btn_today(self) -> &'static str {
        match self {
            Language::Zh => "回到今天",
            Language::En => "Today",
            Language::Ja => "今日へ",
            Language::Ko => "오늘로",
        }
    }

    pub fn legend_less(self) -> &'static str {
        match self {
            Language::Zh | Language::Ja => "少",
            Language::En => "Less",
            Language::Ko => "적음",
        }
    }

    pub fn legend_more(self) -> &'static str {
        match self {
            Language::Zh | Language::Ja => "多",
            Language::En => "More",
            Language::Ko => "많음",
        }
    }

    pub fn heatmap_prefix(self, hovered: bool, is_today: bool) -> &'static str {
        match (self, hovered, is_today) {
            (Language::Zh, true, _) => "预览",
            (Language::Zh, false, true) => "已选 · 今天",
            (Language::Zh, false, false) => "已选",
            (Language::En, true, _) => "Preview",
            (Language::En, false, true) => "Selected · Today",
            (Language::En, false, false) => "Selected",
            (Language::Ja, true, _) => "プレビュー",
            (Language::Ja, false, true) => "選択中 · 今日",
            (Language::Ja, false, false) => "選択中",
            (Language::Ko, true, _) => "미리보기",
            (Language::Ko, false, true) => "선택됨 · 오늘",
            (Language::Ko, false, false) => "선택됨",
        }
    }

    pub fn heatmap_empty_readout(self, prefix: &str, date: NaiveDate) -> String {
        let ds = date.format("%Y-%m-%d");
        let wd = self.weekday_name(date);
        match self {
            Language::Zh => format!("{prefix} {ds} ({wd}) · 0 次敲击（点击任意格子查看当日小时统计）"),
            Language::En => format!("{prefix} {ds} ({wd}) · 0 keys (click any tile to inspect hourly breakdown)"),
            Language::Ja => format!("{prefix} {ds} ({wd}) · 0 回（日付クリックで時間帯別統計を表示）"),
            Language::Ko => format!("{prefix} {ds} ({wd}) · 0회 (날짜 클릭 시 시간대별 통계 표시)"),
        }
    }

    pub fn heatmap_filled_readout(
        self,
        prefix: &str,
        date: NaiveDate,
        total: u64,
        active_mins: u32,
        span: &str,
    ) -> String {
        let ds = date.format("%Y-%m-%d");
        let wd = self.weekday_name(date);
        let n = format_number(total);
        let dur = self.format_duration(active_mins);
        match self {
            Language::Zh => format!("{prefix} {ds} ({wd}) · {n} 次 · 活跃 {dur}{span}"),
            Language::En => format!("{prefix} {ds} ({wd}) · {n} keys · Active {dur}{span}"),
            Language::Ja => format!("{prefix} {ds} ({wd}) · {n} 回 · 活動 {dur}{span}"),
            Language::Ko => format!("{prefix} {ds} ({wd}) · {n}회 · 활성 {dur}{span}"),
        }
    }

    pub fn hourly_title(self, date: NaiveDate, is_today: bool) -> String {
        let ds = date.format("%Y-%m-%d");
        let wd = self.weekday_name(date);
        match (self, is_today) {
            (Language::Zh, true) => format!("今日按小时统计 ({ds})"),
            (Language::Zh, false) => format!("{ds} ({wd}) 按小时统计"),
            (Language::En, true) => format!("Hourly Activity Today ({ds})"),
            (Language::En, false) => format!("Hourly Activity · {ds} ({wd})"),
            (Language::Ja, true) => format!("今日の時間帯別統計 ({ds})"),
            (Language::Ja, false) => format!("{ds} ({wd}) の時間帯別統計"),
            (Language::Ko, true) => format!("오늘 시간대별 통계 ({ds})"),
            (Language::Ko, false) => format!("{ds} ({wd}) 시간대별 통계"),
        }
    }

    pub fn total_badge(self, total: u64) -> String {
        let n = format_number(total);
        match self {
            Language::Zh => format!("共 {n} 次"),
            Language::En => format!("Total {n}"),
            Language::Ja => format!("合計 {n} 回"),
            Language::Ko => format!("총 {n}회"),
        }
    }

    pub fn hourly_hover_readout(self, h: usize, count: u64, mins: u8, pct: f64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("时段 {h:02}:00–{h:02}:59 · {n} 次敲击 · 活跃 {mins} 分钟 · 占当日 {pct:.1}%"),
            Language::En => format!("{h:02}:00–{h:02}:59 · {n} keys · Active {mins}m · {pct:.1}% of day"),
            Language::Ja => format!("{h:02}:00–{h:02}:59 · {n} 回 · 活動 {mins} 分 · 割合 {pct:.1}%"),
            Language::Ko => format!("{h:02}:00–{h:02}:59 · {n}회 · 활성 {mins}분 · 비중 {pct:.1}%"),
        }
    }

    pub fn hourly_peak_readout(self, h: usize, count: u64, span: &str) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("当日最高频小时：{h:02}:00–{h:02}:59（{n} 次）{span} · 悬停柱状图查看每小时详情"),
            Language::En => format!("Peak hour: {h:02}:00–{h:02}:59 ({n} keys){span} · Hover bars for details"),
            Language::Ja => format!("最多時間帯：{h:02}:00–{h:02}:59（{n} 回）{span} · バーにホバーで詳細表示"),
            Language::Ko => format!("최다 시간대: {h:02}:00–{h:02}:59 ({n}회){span} · 막대에 마우스를 올려 상세 보기"),
        }
    }

    pub fn hourly_empty_readout(self) -> &'static str {
        match self {
            Language::Zh => "当日暂无按键记录，正常打字即可自动开始统计。",
            Language::En => "No keystrokes recorded on this day yet. Just type normally to start.",
            Language::Ja => "この日の記録はありません。普段通りタイピングすると自動で記録されます。",
            Language::Ko => "이 날짜에는 기록이 없습니다. 평소처럼 타이핑하면 자동으로 기록됩니다.",
        }
    }

    // ---- Scope Selector ----

    pub fn scope_selected_day(self) -> &'static str {
        match self {
            Language::Zh => "所选单日",
            Language::En => "Selected Day",
            Language::Ja => "選択日",
            Language::Ko => "선택한 날",
        }
    }

    pub fn scope_last_7d(self) -> &'static str {
        match self {
            Language::Zh => "近 7 天",
            Language::En => "Last 7 Days",
            Language::Ja => "直近7日",
            Language::Ko => "최근 7일",
        }
    }

    pub fn scope_whole_year(self) -> &'static str {
        match self {
            Language::Zh => "全年",
            Language::En => "Full Year",
            Language::Ja => "年間",
            Language::Ko => "연간",
        }
    }

    pub fn scope_today_label(self, date: NaiveDate) -> String {
        let md = date.format("%m-%d");
        match self {
            Language::Zh => format!("今日 ({md})"),
            Language::En => format!("Today ({md})"),
            Language::Ja => format!("今日 ({md})"),
            Language::Ko => format!("오늘 ({md})"),
        }
    }

    pub fn scope_year_label(self, year: i32) -> String {
        match self {
            Language::Zh => format!("{year} 全年"),
            Language::En => format!("Year {year}"),
            Language::Ja => format!("{year} 年間"),
            Language::Ko => format!("{year}년 전체"),
        }
    }

    // ---- Keyboard Tab ----

    pub fn kbd_page_title(self) -> &'static str {
        match self {
            Language::Zh => "全键盘与字母统计",
            Language::En => "Keyboard & Letter Stats",
            Language::Ja => "キーボード・文字統計",
            Language::Ko => "키보드 및 알파벳 통계",
        }
    }

    pub fn kbd_heatmap_title(self) -> &'static str {
        match self {
            Language::Zh => "键盘热力图",
            Language::En => "Keyboard Heatmap",
            Language::Ja => "キーボードヒートマップ",
            Language::Ko => "키보드 히트맵",
        }
    }

    pub fn kbd_heatmap_hint(self) -> &'static str {
        match self {
            Language::Zh => "颜色深度按对数比例归一化，悬停任意键帽查看精确次数",
            Language::En => "Log-scaled intensity · Hover any keycap for exact count",
            Language::Ja => "対数スケールで色分け · キーにホバーで詳細を表示",
            Language::Ko => "로그 스케일 색상 · 키캡에 마우스를 올려 상세 확인",
        }
    }

    pub fn kbd_hover_readout(self, key_name: &str, count: u64, pct: f64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("按键 {key_name} · {n} 次 · 占比 {pct:.2}%"),
            Language::En => format!("Key {key_name} · {n} hits · {pct:.2}% of total"),
            Language::Ja => format!("キー {key_name} · {n} 回 · 割合 {pct:.2}%"),
            Language::Ko => format!("키 {key_name} · {n}회 · 비중 {pct:.2}%"),
        }
    }

    pub fn kbd_most_pressed(self, list: &str) -> String {
        match self {
            Language::Zh => format!("最常按：{list}"),
            Language::En => format!("Top keys: {list}"),
            Language::Ja => format!("最頻キー：{list}"),
            Language::Ko => format!("자주 누른 키: {list}"),
        }
    }

    pub fn kbd_empty(self) -> &'static str {
        match self {
            Language::Zh => "暂无键盘数据，敲击几个按键即可点亮键帽。",
            Language::En => "No keystroke data yet. Start typing to light up the keyboard.",
            Language::Ja => "データがありません。キーを押すとヒートマップが点灯します。",
            Language::Ko => "데이터가 없습니다. 키를 누르면 히트맵이 표시됩니다.",
        }
    }

    pub fn az_title(self) -> &'static str {
        match self {
            Language::Zh => "A–Z 字母频次",
            Language::En => "A–Z Letter Frequency",
            Language::Ja => "A–Z アルファベット頻度",
            Language::Ko => "A–Z 알파벳 빈도",
        }
    }

    pub fn sort_az(self) -> &'static str {
        match self {
            Language::Zh => "A–Z 顺序",
            Language::En => "A–Z",
            Language::Ja => "A–Z順",
            Language::Ko => "A–Z순",
        }
    }

    pub fn sort_freq(self) -> &'static str {
        match self {
            Language::Zh => "按频次排序",
            Language::En => "By Frequency",
            Language::Ja => "頻度順",
            Language::Ko => "빈도순",
        }
    }

    pub fn az_hover(self, letter: &str, count: u64, pct: f64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("字母 {letter} · {n} 次 · 占全部字母 {pct:.1}%"),
            Language::En => format!("Letter {letter} · {n} hits · {pct:.1}% of letters"),
            Language::Ja => format!("文字 {letter} · {n} 回 · 文字全体の {pct:.1}%"),
            Language::Ko => format!("문자 {letter} · {n}회 · 전체 알파벳의 {pct:.1}%"),
        }
    }

    pub fn az_summary(self, total_letters: u64, pct: f64) -> String {
        let n = format_number(total_letters);
        match self {
            Language::Zh => format!("全部字母共敲击 {n} 次（占总按键 {pct:.1}%）"),
            Language::En => format!("{n} letter presses total ({pct:.1}% of all keys)"),
            Language::Ja => format!("アルファベット合計 {n} 回（全体の {pct:.1}%）"),
            Language::Ko => format!("알파벳 총 {n}회 (전체 키의 {pct:.1}%)"),
        }
    }

    pub fn top_keys_title(self) -> &'static str {
        match self {
            Language::Zh => "高频按键 Top 10",
            Language::En => "Top 10 Keys",
            Language::Ja => "よく使うキー Top 10",
            Language::Ko => "자주 누른 키 Top 10",
        }
    }

    pub fn key_categories_title(self) -> &'static str {
        match self {
            Language::Zh => "按键分类占比",
            Language::En => "Key Categories",
            Language::Ja => "キー分類別割合",
            Language::Ko => "키 분류별 비중",
        }
    }

    pub fn category_label(self, cat: KeyCategory) -> &'static str {
        match (self, cat) {
            (Language::Zh, KeyCategory::Letter) => "字母键",
            (Language::Zh, KeyCategory::Digit) => "数字键",
            (Language::Zh, KeyCategory::EditNav) => "编辑与导航",
            (Language::Zh, KeyCategory::Modifier) => "修饰键",
            (Language::Zh, KeyCategory::Symbol) => "标点符号",
            (Language::Zh, KeyCategory::Function) => "功能键",

            (Language::En, KeyCategory::Letter) => "Letters",
            (Language::En, KeyCategory::Digit) => "Digits",
            (Language::En, KeyCategory::EditNav) => "Edit & Nav",
            (Language::En, KeyCategory::Modifier) => "Modifiers",
            (Language::En, KeyCategory::Symbol) => "Symbols",
            (Language::En, KeyCategory::Function) => "Function",

            (Language::Ja, KeyCategory::Letter) => "文字キー",
            (Language::Ja, KeyCategory::Digit) => "数字キー",
            (Language::Ja, KeyCategory::EditNav) => "編集・移動",
            (Language::Ja, KeyCategory::Modifier) => "修飾キー",
            (Language::Ja, KeyCategory::Symbol) => "記号",
            (Language::Ja, KeyCategory::Function) => "ファンクション",

            (Language::Ko, KeyCategory::Letter) => "알파벳",
            (Language::Ko, KeyCategory::Digit) => "숫자",
            (Language::Ko, KeyCategory::EditNav) => "편집/이동",
            (Language::Ko, KeyCategory::Modifier) => "조합 키",
            (Language::Ko, KeyCategory::Symbol) => "기호",
            (Language::Ko, KeyCategory::Function) => "기능 키",
        }
    }

    pub fn hand_balance_title(self) -> &'static str {
        match self {
            Language::Zh => "左右手负载均衡",
            Language::En => "Left / Right Hand Balance",
            Language::Ja => "左右の手バランス",
            Language::Ko => "왼손 / 오른손 균형",
        }
    }

    pub fn hand_left(self, count: u64, pct: f64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("左手 {n} ({pct:.1}%)"),
            Language::En => format!("Left {n} ({pct:.1}%)"),
            Language::Ja => format!("左手 {n} ({pct:.1}%)"),
            Language::Ko => format!("왼손 {n} ({pct:.1}%)"),
        }
    }

    pub fn hand_right(self, count: u64, pct: f64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("右手 {n} ({pct:.1}%)"),
            Language::En => format!("Right {n} ({pct:.1}%)"),
            Language::Ja => format!("右手 {n} ({pct:.1}%)"),
            Language::Ko => format!("오른손 {n} ({pct:.1}%)"),
        }
    }

    pub fn hand_thumb(self, count: u64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("空格（拇指）共 {n} 次"),
            Language::En => format!("Space (thumbs): {n} hits"),
            Language::Ja => format!("スペース（親指）合計 {n} 回"),
            Language::Ko => format!("스페이스(엄지) 총 {n}회"),
        }
    }

    pub fn no_data(self) -> &'static str {
        match self {
            Language::Zh => "暂无数据",
            Language::En => "No data yet",
            Language::Ja => "データなし",
            Language::Ko => "데이터 없음",
        }
    }

    // ---- Shortcuts & Apps Tab ----

    pub fn shortcuts_page_title(self) -> &'static str {
        match self {
            Language::Zh => "快捷键与常用软件",
            Language::En => "Shortcuts & Top Apps",
            Language::Ja => "ショートカットとアプリ",
            Language::Ko => "단축키 및 앱 통계",
        }
    }

    pub fn sc_copy(self) -> &'static str {
        match self {
            Language::Zh => "复制",
            Language::En => "Copy",
            Language::Ja => "コピー",
            Language::Ko => "복사",
        }
    }

    pub fn sc_paste(self) -> &'static str {
        match self {
            Language::Zh => "粘贴",
            Language::En => "Paste",
            Language::Ja => "貼り付け",
            Language::Ko => "붙여넣기",
        }
    }

    pub fn sc_undo(self) -> &'static str {
        match self {
            Language::Zh => "撤回",
            Language::En => "Undo",
            Language::Ja => "元に戻す",
            Language::Ko => "실행 취소",
        }
    }

    pub fn sc_save(self) -> &'static str {
        match self {
            Language::Zh => "保存",
            Language::En => "Save",
            Language::Ja => "保存",
            Language::Ko => "저장",
        }
    }

    pub fn shortcuts_rank_title(self) -> &'static str {
        match self {
            Language::Zh => "组合快捷键排行",
            Language::En => "Top Shortcuts",
            Language::Ja => "ショートカットランキング",
            Language::Ko => "자주 쓴 단축키",
        }
    }

    pub fn shortcuts_distinct(self, count: usize) -> String {
        match self {
            Language::Zh => format!("共 {count} 种"),
            Language::En => format!("{count} unique"),
            Language::Ja => format!("{count} 種類"),
            Language::Ko => format!("총 {count}종"),
        }
    }

    pub fn shortcuts_empty(self) -> &'static str {
        match self {
            Language::Zh => "暂无快捷键记录（尝试按下 Ctrl+C / Ctrl+V / Alt+Tab）",
            Language::En => "No shortcuts yet (try Ctrl+C, Ctrl+V, or Alt+Tab).",
            Language::Ja => "まだ記録がありません（Ctrl+C / Ctrl+V などを押してみてください）",
            Language::Ko => "단축키 기록이 없습니다 (Ctrl+C, Ctrl+V 등을 눌러보세요).",
        }
    }

    pub fn apps_rank_title(self) -> &'static str {
        match self {
            Language::Zh => "常用软件分布",
            Language::En => "Top Applications",
            Language::Ja => "よく使うアプリ",
            Language::Ko => "자주 사용한 앱",
        }
    }

    pub fn apps_disabled_badge(self) -> &'static str {
        match self {
            Language::Zh => "已在设置中关闭",
            Language::En => "Disabled in Settings",
            Language::Ja => "設定でオフ",
            Language::Ko => "설정에서 꺼짐",
        }
    }

    pub fn apps_privacy_hint(self) -> &'static str {
        match self {
            Language::Zh => "仅记录进程名，不含窗口标题",
            Language::En => "Process name only, no window titles",
            Language::Ja => "プロセス名のみ（タイトル非記録）",
            Language::Ko => "프로세스 이름만 기록 (창 제목 미기록)",
        }
    }

    // ---- Year Tab ----

    pub fn year_report_title(self, year: i32) -> String {
        match self {
            Language::Zh => format!("{year} 年度键盘报告"),
            Language::En => format!("{year} Year in Review"),
            Language::Ja => format!("{year} 年間タイピングレポート"),
            Language::Ko => format!("{year}년 연간 리포트"),
        }
    }

    pub fn year_kpi_total(self) -> &'static str {
        match self {
            Language::Zh => "全年总敲击",
            Language::En => "Total Keystrokes",
            Language::Ja => "年間総打鍵数",
            Language::Ko => "연간 총 타수",
        }
    }

    pub fn year_kpi_active_days(self) -> &'static str {
        match self {
            Language::Zh => "活跃天数",
            Language::En => "Active Days",
            Language::Ja => "活動日数",
            Language::Ko => "활동 일수",
        }
    }

    pub fn year_kpi_daily_avg(self) -> &'static str {
        match self {
            Language::Zh => "活跃日均",
            Language::En => "Daily Average",
            Language::Ja => "1日平均",
            Language::Ko => "일일 평균",
        }
    }

    pub fn year_kpi_active_time(self) -> &'static str {
        match self {
            Language::Zh => "累计活跃时长",
            Language::En => "Total Active Time",
            Language::Ja => "累計アクティブ時間",
            Language::Ko => "누적 활성 시간",
        }
    }

    pub fn monthly_trend_title(self) -> &'static str {
        match self {
            Language::Zh => "月度敲击趋势",
            Language::En => "Monthly Trend",
            Language::Ja => "月別トレンド",
            Language::Ko => "월별 추이",
        }
    }

    pub fn monthly_hover(self, year: i32, month: &str, count: u64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("{year} 年 {month}：共 {n} 次敲击"),
            Language::En => format!("{month} {year}: {n} keystrokes"),
            Language::Ja => format!("{year} 年 {month}：合計 {n} 回"),
            Language::Ko => format!("{year}년 {month}: 총 {n}회"),
        }
    }

    pub fn hover_bar_hint(self) -> &'static str {
        match self {
            Language::Zh => "悬停柱状图查看每月精确统计",
            Language::En => "Hover any bar to inspect monthly totals",
            Language::Ja => "バーにホバーして月別詳細を確認",
            Language::Ko => "막대에 마우스를 올려 월별 상세 확인",
        }
    }

    pub fn weekday_title(self) -> &'static str {
        match self {
            Language::Zh => "星期节奏（周一至周日）",
            Language::En => "Day-of-Week Rhythm",
            Language::Ja => "曜日別リズム（月〜日）",
            Language::Ko => "요일별 리듬 (월~일)",
        }
    }

    pub fn weekday_hover(self, wd: &str, count: u64, pct: f64) -> String {
        let n = format_number(count);
        match self {
            Language::Zh => format!("{wd} 累计 {n} 次（占比 {pct:.1}%）"),
            Language::En => format!("{wd}: {n} keys ({pct:.1}%)"),
            Language::Ja => format!("{wd}曜 累計 {n} 回（{pct:.1}%）"),
            Language::Ko => format!("{wd}요일 누적 {n}회 ({pct:.1}%)"),
        }
    }

    pub fn weekday_vs_weekend(self, weekday: u64, weekend: u64) -> String {
        let a = format_number(weekday);
        let b = format_number(weekend);
        match self {
            Language::Zh => format!("工作日 {a} 次 · 周末 {b} 次"),
            Language::En => format!("Weekdays {a} · Weekends {b}"),
            Language::Ja => format!("平日 {a} 回 · 週末 {b} 回"),
            Language::Ko => format!("평일 {a}회 · 주말 {b}회"),
        }
    }

    pub fn milestones_title(self) -> &'static str {
        match self {
            Language::Zh => "年度印记与趣味换算",
            Language::En => "Milestones & Fun Stats",
            Language::Ja => "年間マイルストーン",
            Language::Ko => "연간 기록 및 환산",
        }
    }

    pub fn milestone_labels(self) -> [&'static str; 6] {
        match self {
            Language::Zh => [
                "最勤奋的一天",
                "全年最活跃时段",
                "最长连续打卡",
                "年度峰值手速",
                "手指估算移动距离",
                "约合满页 A4 文档",
            ],
            Language::En => [
                "Most Active Day",
                "Busiest Hour of Year",
                "Longest Streak",
                "Peak Typing Speed",
                "Est. Finger Travel",
                "Est. Full A4 Pages",
            ],
            Language::Ja => [
                "最も打鍵した日",
                "年間最頻時間帯",
                "最長連続記録",
                "年間最高速度",
                "推定指移動距離",
                "A4 用紙換算",
            ],
            Language::Ko => [
                "가장 활발한 날",
                "연간 최다 시간대",
                "최장 연속 기록",
                "연간 최고 속도",
                "추정 손가락 이동 거리",
                "A4 용지 환산",
            ],
        }
    }

    pub fn format_distance(self, meters: f64) -> String {
        match self {
            Language::Zh => {
                if meters >= 1000.0 {
                    format!("约 {:.2} 公里", meters / 1000.0)
                } else {
                    format!("约 {:.1} 米", meters)
                }
            }
            Language::En => {
                if meters >= 1000.0 {
                    format!("~{:.2} km", meters / 1000.0)
                } else {
                    format!("~{:.1} m", meters)
                }
            }
            Language::Ja => {
                if meters >= 1000.0 {
                    format!("約 {:.2} km", meters / 1000.0)
                } else {
                    format!("約 {:.1} m", meters)
                }
            }
            Language::Ko => {
                if meters >= 1000.0 {
                    format!("약 {:.2} km", meters / 1000.0)
                } else {
                    format!("약 {:.1} m", meters)
                }
            }
        }
    }

    pub fn format_pages(self, pages: f64) -> String {
        match self {
            Language::Zh => format!("约 {pages:.1} 页"),
            Language::En => format!("~{pages:.1} pages"),
            Language::Ja => format!("約 {pages:.1} ページ"),
            Language::Ko => format!("약 {pages:.1}쪽"),
        }
    }

    // ---- Settings Tab ----

    pub fn settings_title(self) -> &'static str {
        match self {
            Language::Zh => "设置与隐私",
            Language::En => "Settings & Privacy",
            Language::Ja => "設定とプライバシー",
            Language::Ko => "설정 및 개인정보",
        }
    }

    pub fn settings_appearance_card(self) -> &'static str {
        match self {
            Language::Zh => "外观与语言",
            Language::En => "Appearance & Language",
            Language::Ja => "外観と言語",
            Language::Ko => "외관 및 언어",
        }
    }

    pub fn label_language(self) -> &'static str {
        match self {
            Language::Zh => "界面语言",
            Language::En => "Language",
            Language::Ja => "表示言語",
            Language::Ko => "표시 언어",
        }
    }

    pub fn label_theme_mode(self) -> &'static str {
        match self {
            Language::Zh => "主题模式",
            Language::En => "Theme",
            Language::Ja => "テーマ",
            Language::Ko => "테마",
        }
    }

    pub fn theme_mode_options(self) -> [(ThemeMode, &'static str); 3] {
        match self {
            Language::Zh => [
                (ThemeMode::System, "跟随系统"),
                (ThemeMode::Light, "浅色"),
                (ThemeMode::Dark, "深色"),
            ],
            Language::En => [
                (ThemeMode::System, "System"),
                (ThemeMode::Light, "Light"),
                (ThemeMode::Dark, "Dark"),
            ],
            Language::Ja => [
                (ThemeMode::System, "システム連動"),
                (ThemeMode::Light, "ライト"),
                (ThemeMode::Dark, "ダーク"),
            ],
            Language::Ko => [
                (ThemeMode::System, "시스템 설정"),
                (ThemeMode::Light, "라이트"),
                (ThemeMode::Dark, "다크"),
            ],
        }
    }

    pub fn label_palette(self) -> &'static str {
        match self {
            Language::Zh => "热力图配色",
            Language::En => "Heatmap Palette",
            Language::Ja => "配色パレット",
            Language::Ko => "히트맵 색상",
        }
    }

    pub fn palette_options(self) -> [(HeatmapPalette, &'static str); 4] {
        match self {
            Language::Zh => [
                (HeatmapPalette::Emerald, "森林绿 (GitHub)"),
                (HeatmapPalette::Ocean, "深海蓝"),
                (HeatmapPalette::Amber, "暖琥珀"),
                (HeatmapPalette::Violet, "星云紫"),
            ],
            Language::En => [
                (HeatmapPalette::Emerald, "Emerald (GitHub)"),
                (HeatmapPalette::Ocean, "Ocean Blue"),
                (HeatmapPalette::Amber, "Warm Amber"),
                (HeatmapPalette::Violet, "Nebula Violet"),
            ],
            Language::Ja => [
                (HeatmapPalette::Emerald, "エメラルド (GitHub)"),
                (HeatmapPalette::Ocean, "オーシャンブルー"),
                (HeatmapPalette::Amber, "アンバー"),
                (HeatmapPalette::Violet, "バイオレット"),
            ],
            Language::Ko => [
                (HeatmapPalette::Emerald, "에메랄드 (GitHub)"),
                (HeatmapPalette::Ocean, "오션 블루"),
                (HeatmapPalette::Amber, "앰버"),
                (HeatmapPalette::Violet, "바이올렛"),
            ],
        }
    }

    pub fn label_daily_goal(self) -> &'static str {
        match self {
            Language::Zh => "每日敲击目标",
            Language::En => "Daily Keystroke Goal",
            Language::Ja => "1日の目標打鍵数",
            Language::Ko => "일일 목표 타수",
        }
    }

    pub fn settings_bg_card(self) -> &'static str {
        match self {
            Language::Zh => "静默后台运行",
            Language::En => "Silent Background Mode",
            Language::Ja => "バックグラウンド動作",
            Language::Ko => "백그라운드 실행",
        }
    }

    pub fn switch_autostart(self) -> &'static str {
        match self {
            Language::Zh => "开机静默自启（托盘常驻）",
            Language::En => "Launch silently at login (tray mode)",
            Language::Ja => "ログイン時にバックグラウンド自動起動",
            Language::Ko => "로그인 시 트레이로 자동 실행",
        }
    }

    pub fn switch_track_apps(self) -> &'static str {
        match self {
            Language::Zh => "统计前景软件名称（如 Code.exe）",
            Language::En => "Track active app name (e.g. Code.exe)",
            Language::Ja => "アクティブアプリ名を記録（プロセス名のみ）",
            Language::Ko => "활성 앱 이름 기록 (프로세스명만)",
        }
    }

    pub fn switch_global_hotkey(self) -> &'static str {
        match self {
            Language::Zh => "启用全局呼出快捷键 (Ctrl+Alt+K)",
            Language::En => "Enable global toggle shortcut (Ctrl+Alt+K)",
            Language::Ja => "グローバル表示ショートカット (Ctrl+Alt+K)",
            Language::Ko => "전역 창 전환 단축키 사용 (Ctrl+Alt+K)",
        }
    }

    pub fn switch_close_to_tray(self) -> &'static str {
        match self {
            Language::Zh => "关闭窗口时缩小到托盘 / 状态栏（不退出）",
            Language::En => "Minimize to tray / status bar on close",
            Language::Ja => "閉じる時にトレイ／ステータスバーへ最小化",
            Language::Ko => "닫기 시 트레이/상태 표시줄로 최소화",
        }
    }

    pub fn close_behavior_tip(self, close_to_tray: bool) -> &'static str {
        match (self, close_to_tray) {
            (Language::Zh, true) => {
                "当前：点击关闭按钮会隐藏到托盘/状态栏继续默默记录，右键托盘图标可彻底退出。"
            }
            (Language::Zh, false) => {
                "当前：点击关闭按钮将直接保存数据并退出程序（停止后台统计）。"
            }
            (Language::En, true) => {
                "Closing the window hides it to the tray / status bar while recording continues. Right-click the tray icon to quit."
            }
            (Language::En, false) => {
                "Closing the window saves your data and quits the application immediately."
            }
            (Language::Ja, true) => {
                "閉じるボタンでトレイ／ステータスバーに常駐して記録を継続します。完全終了はトレイを右クリックしてください。"
            }
            (Language::Ja, false) => {
                "閉じるボタンを押すとデータを保存してアプリを完全に終了します。"
            }
            (Language::Ko, true) => {
                "닫기 버튼을 누르면 트레이/상태 표시줄로 숨겨져 기록을 계속합니다. 완전 종료는 트레이 아이콘을 우클릭하세요."
            }
            (Language::Ko, false) => {
                "닫기 버튼을 누르면 데이터를 저장하고 프로그램을 바로 종료합니다."
            }
        }
    }

    pub fn settings_data_card(self) -> &'static str {
        match self {
            Language::Zh => "数据与隐私",
            Language::En => "Data & Privacy",
            Language::Ja => "データとプライバシー",
            Language::Ko => "데이터 및 개인정보",
        }
    }

    pub fn label_data_dir(self, path: &str) -> String {
        match self {
            Language::Zh => format!("数据目录：{path}"),
            Language::En => format!("Data folder: {path}"),
            Language::Ja => format!("保存先：{path}"),
            Language::Ko => format!("저장 경로: {path}"),
        }
    }

    pub fn btn_save_now(self) -> &'static str {
        match self {
            Language::Zh => "立即保存数据",
            Language::En => "Save Now",
            Language::Ja => "今すぐ保存",
            Language::Ko => "지금 저장",
        }
    }

    pub fn btn_export_csv(self, year: i32) -> String {
        match self {
            Language::Zh => format!("导出 {year} 年 CSV"),
            Language::En => format!("Export {year} CSV"),
            Language::Ja => format!("{year} 年 CSV エクスポート"),
            Language::Ko => format!("{year}년 CSV 내보내기"),
        }
    }

    pub fn btn_open_folder(self) -> &'static str {
        match self {
            Language::Zh => "打开数据目录",
            Language::En => "Open Folder",
            Language::Ja => "フォルダを開く",
            Language::Ko => "폴더 열기",
        }
    }

    pub fn privacy_note(self) -> &'static str {
        match self {
            Language::Zh => "隐私承诺：本工具 100% 本地离线、0 联网，仅统计每个按键的累计次数、组合快捷键与小时分布，绝不记录您输入的任何文字、句子、密码或窗口标题。",
            Language::En => "Privacy Promise: 100% offline with zero network access. Only aggregate key counts, shortcut counts, and hourly distributions are stored locally — never typed text, passwords, or window titles.",
            Language::Ja => "プライバシー方針：100% オフライン・通信ゼロ。キーの累計回数・ショートカット・時間帯分布のみをローカル保存し、入力文字やパスワード、ウィンドウタイトルは一切記録しません。",
            Language::Ko => "개인정보 약속: 100% 오프라인·네트워크 통신 없음. 키 누적 횟수, 단축키, 시간대별 분포만 로컬에 저장하며 입력된 텍스트, 비밀번호, 창 제목은 절대 기록하지 않습니다.",
        }
    }

    pub fn notice_saved(self) -> &'static str {
        match self {
            Language::Zh => "数据已安全写入本地文件",
            Language::En => "Data saved locally",
            Language::Ja => "ローカルに保存しました",
            Language::Ko => "로컬에 저장되었습니다",
        }
    }

    pub fn notice_autostart_on(self) -> &'static str {
        match self {
            Language::Zh => "已开启开机静默自启",
            Language::En => "Silent startup enabled",
            Language::Ja => "自動起動を有効にしました",
            Language::Ko => "자동 실행이 켜졌습니다",
        }
    }

    pub fn notice_autostart_off(self) -> &'static str {
        match self {
            Language::Zh => "已关闭开机自启",
            Language::En => "Startup disabled",
            Language::Ja => "自動起動を無効にしました",
            Language::Ko => "자동 실행이 꺼졌습니다",
        }
    }

    pub fn notice_exported(self, path: &str) -> String {
        match self {
            Language::Zh => format!("已导出：{path}"),
            Language::En => format!("Exported: {path}"),
            Language::Ja => format!("書き出しました：{path}"),
            Language::Ko => format!("내보내기 완료: {path}"),
        }
    }

    pub fn friendly_key_name(self, key_id: &str) -> &str {
        match (self, key_id) {
            (Language::Zh, "Space") => "Space (空格)",
            (Language::Zh, "Enter" | "NumEnter") => "Enter (回车)",
            (Language::Zh, "Backspace") => "Backspace (退格)",
            (Language::Zh, "LShift") => "左 Shift",
            (Language::Zh, "RShift") => "右 Shift",
            (Language::Zh, "LCtrl") => "左 Ctrl",
            (Language::Zh, "RCtrl") => "右 Ctrl",
            (Language::Zh, "LAlt") => "左 Alt",
            (Language::Zh, "RAlt") => "右 Alt",
            (Language::Zh, "LWin") => "左 Win",
            (Language::Zh, "RWin") => "右 Win",
            (Language::Zh, "Up") => "↑ 方向上",
            (Language::Zh, "Down") => "↓ 方向下",
            (Language::Zh, "Left") => "← 方向左",
            (Language::Zh, "Right") => "→ 方向右",

            (Language::En, "LShift") => "Left Shift",
            (Language::En, "RShift") => "Right Shift",
            (Language::En, "LCtrl") => "Left Ctrl",
            (Language::En, "RCtrl") => "Right Ctrl",
            (Language::En, "LAlt") => "Left Alt",
            (Language::En, "RAlt") => "Right Alt",
            (Language::En, "LWin") => "Left Win/Cmd",
            (Language::En, "RWin") => "Right Win/Cmd",
            (Language::En, "Up") => "↑ Up",
            (Language::En, "Down") => "↓ Down",
            (Language::En, "Left") => "← Left",
            (Language::En, "Right") => "→ Right",

            (Language::Ja, "Space") => "Space (スペース)",
            (Language::Ja, "Enter" | "NumEnter") => "Enter (エンター)",
            (Language::Ja, "Backspace") => "Backspace (削除)",
            (Language::Ja, "LShift") => "左 Shift",
            (Language::Ja, "RShift") => "右 Shift",
            (Language::Ja, "LCtrl") => "左 Ctrl",
            (Language::Ja, "RCtrl") => "右 Ctrl",
            (Language::Ja, "LAlt") => "左 Alt",
            (Language::Ja, "RAlt") => "右 Alt",

            (Language::Ko, "Space") => "Space (스페이스)",
            (Language::Ko, "Enter" | "NumEnter") => "Enter (엔터)",
            (Language::Ko, "Backspace") => "Backspace (백스페이스)",
            (Language::Ko, "LShift") => "왼쪽 Shift",
            (Language::Ko, "RShift") => "오른쪽 Shift",
            (Language::Ko, "LCtrl") => "왼쪽 Ctrl",
            (Language::Ko, "RCtrl") => "오른쪽 Ctrl",
            (Language::Ko, "LAlt") => "왼쪽 Alt",
            (Language::Ko, "RAlt") => "오른쪽 Alt",

            (_, other) => other,
        }
    }

    // ---- Version Update & About / Rights ----

    pub fn update_card_title(self) -> &'static str {
        match self {
            Language::Zh => "版本与更新",
            Language::En => "Version & Updates",
            Language::Ja => "バージョンと更新",
            Language::Ko => "버전 및 업데이트",
        }
    }

    pub fn current_version_label(self, ver: &str) -> String {
        match self {
            Language::Zh => format!("当前版本：v{ver}"),
            Language::En => format!("Current version: v{ver}"),
            Language::Ja => format!("現在のバージョン：v{ver}"),
            Language::Ko => format!("현재 버전: v{ver}"),
        }
    }

    pub fn update_manual_hint(self) -> &'static str {
        match self {
            Language::Zh => "平时 0 后台联网，仅在您手动点击「检查更新」时查询 GitHub Releases。",
            Language::En => "Zero background network traffic. Checks GitHub Releases only when you click below.",
            Language::Ja => "バックグラウンド通信ゼロ。下のボタンを押した時だけ GitHub Releases を確認します。",
            Language::Ko => "백그라운드 통신 없음. 아래 버튼을 누를 때만 GitHub Releases를 확인합니다.",
        }
    }

    pub fn btn_check_update(self) -> &'static str {
        match self {
            Language::Zh => "检查更新",
            Language::En => "Check for Updates",
            Language::Ja => "更新を確認",
            Language::Ko => "업데이트 확인",
        }
    }

    pub fn btn_checking(self) -> &'static str {
        match self {
            Language::Zh => "正在检查...",
            Language::En => "Checking...",
            Language::Ja => "確認中...",
            Language::Ko => "확인 중...",
        }
    }

    pub fn btn_downloading(self) -> &'static str {
        match self {
            Language::Zh => "正在下载...",
            Language::En => "Downloading...",
            Language::Ja => "ダウンロード中...",
            Language::Ko => "다운로드 중...",
        }
    }

    pub fn btn_download_installer(self) -> &'static str {
        match self {
            Language::Zh => "下载安装包",
            Language::En => "Download Package",
            Language::Ja => "パッケージを取得",
            Language::Ko => "설치 파일 받기",
        }
    }

    pub fn btn_open_releases(self) -> &'static str {
        match self {
            Language::Zh => "查看版本页",
            Language::En => "View Releases",
            Language::Ja => "リリースページ",
            Language::Ko => "릴리스 페이지",
        }
    }

    pub fn btn_reveal_download(self) -> &'static str {
        match self {
            Language::Zh => "打开安装包位置",
            Language::En => "Show in Folder",
            Language::Ja => "保存先を開く",
            Language::Ko => "폴더에서 보기",
        }
    }

    pub fn update_up_to_date(self, ver: &str) -> String {
        match self {
            Language::Zh => format!("已是最新版本 (v{ver})"),
            Language::En => format!("You're up to date (v{ver})"),
            Language::Ja => format!("最新バージョンです (v{ver})"),
            Language::Ko => format!("최신 버전입니다 (v{ver})"),
        }
    }

    pub fn update_available(self, ver: &str) -> String {
        match self {
            Language::Zh => format!("发现新版本 v{ver}"),
            Language::En => format!("New version available: v{ver}"),
            Language::Ja => format!("新しいバージョン v{ver} があります"),
            Language::Ko => format!("새 버전 v{ver} 사용 가능"),
        }
    }

    pub fn update_downloaded(self, path: &str) -> String {
        match self {
            Language::Zh => format!("安装包已下载：{path}（退出当前程序后替换或安装即可）"),
            Language::En => format!("Downloaded: {path} (quit current app to replace/install)"),
            Language::Ja => format!("保存完了：{path}（終了後に置き換え・インストールしてください）"),
            Language::Ko => format!("다운로드 완료: {path} (종료 후 교체/설치하세요)"),
        }
    }

    pub fn update_failed(self, err: &str) -> String {
        match self {
            Language::Zh => format!("检查/下载失败：{err}"),
            Language::En => format!("Update check failed: {err}"),
            Language::Ja => format!("更新確認に失敗：{err}"),
            Language::Ko => format!("업데이트 확인 실패: {err}"),
        }
    }

    pub fn about_card_title(self) -> &'static str {
        match self {
            Language::Zh => "关于与权益声明",
            Language::En => "About & User Rights",
            Language::Ja => "このアプリと権利について",
            Language::Ko => "정보 및 권리 안내",
        }
    }

    pub fn about_tagline(self) -> &'static str {
        match self {
            Language::Zh => "基于 Rust + CPUI 构建的极简本地键盘统计工具，纯 CPU 渲染，零 GPU 占用。",
            Language::En => "Minimalist local keystroke tracker built with Rust + CPUI. Pure CPU rendering, zero GPU.",
            Language::Ja => "Rust + CPUI 製・CPU 描画の軽量ローカルタイピング統計ツール（GPU 不要）。",
            Language::Ko => "Rust + CPUI 기반 초경량 로컬 키보드 통계 도구 (순수 CPU 렌더링, GPU 미사용).",
        }
    }

    pub fn about_rights_items(self) -> [&'static str; 4] {
        match self {
            Language::Zh => [
                "• 开源许可：采用 MIT License 协议开源，个人与商业均可免费使用、修改与分发。",
                "• 数据归属：所有统计数据 100% 归您个人所有，以本地明文 JSON 存储，随时可导出或删除。",
                "• 隐私权益：绝不采集、上传或共享任何输入文字、密码或窗口标题，无广告、无订阅、无追踪。",
                "• 免责声明：软件按「现状 (AS IS)」提供，作者不对因使用或数据丢失造成的间接损失承担责任。",
            ],
            Language::En => [
                "• Open Source: Licensed under MIT License — free for personal & commercial use, modification, and distribution.",
                "• Data Ownership: 100% of your stats belong to you in local plain JSON — export or delete anytime.",
                "• Privacy Rights: Never collects typed text, passwords, or window titles. No ads, no subscriptions, no tracking.",
                "• Disclaimer: Provided \"AS IS\" without warranty of any kind.",
            ],
            Language::Ja => [
                "• オープンソース：MIT License 準拠。個人・商用を問わず無料で使用・改変・再配布できます。",
                "• データの所有権：統計データは 100% ローカル JSON として保存され、いつでも出力・削除可能です。",
                "• プライバシー：入力文字・パスワード・ウィンドウタイトルは一切収集せず、広告・追跡もありません。",
                "• 免責事項：本ソフトは無保証（AS IS）で提供されます。",
            ],
            Language::Ko => [
                "• 오픈소스: MIT License로 제공되며 개인·상업적 용도 모두 무료로 사용·수정·배포할 수 있습니다.",
                "• 데이터 소유권: 모든 통계는 로컬 JSON으로 100% 사용자 소유이며 언제든 내보내거나 삭제할 수 있습니다.",
                "• 개인정보 권리: 입력 문자·비밀번호·창 제목을 수집하지 않으며 광고·구독·추적이 없습니다.",
                "• 면책 조항: 본 소프트웨어는 어떠한 보증 없이 \"있는 그대로(AS IS)\" 제공됩니다.",
            ],
        }
    }

    pub fn btn_github_repo(self) -> &'static str {
        match self {
            Language::Zh => "GitHub 仓库",
            Language::En => "GitHub Repo",
            Language::Ja => "GitHub リポジトリ",
            Language::Ko => "GitHub 저장소",
        }
    }

    // ---- Feature 1: App Blacklist ----

    pub fn label_ignored_apps(self) -> &'static str {
        match self {
            Language::Zh => "忽略软件名单（如游戏防误计，逗号分隔）",
            Language::En => "Ignored apps (e.g. games, comma-separated)",
            Language::Ja => "除外アプリ（ゲーム等の誤計測防止・カンマ区切り）",
            Language::Ko => "제외할 앱 목록 (게임 등, 쉼표로 구분)",
        }
    }

    pub fn placeholder_ignored_apps(self) -> &'static str {
        match self {
            Language::Zh => "例如: cs2.exe, GenshinImpact.exe, Valorant",
            Language::En => "e.g. cs2.exe, GenshinImpact.exe, Dota2",
            Language::Ja => "例: cs2.exe, GenshinImpact.exe, Steam",
            Language::Ko => "예: cs2.exe, GenshinImpact.exe, League",
        }
    }

    pub fn btn_apply(self) -> &'static str {
        match self {
            Language::Zh => "应用",
            Language::En => "Apply",
            Language::Ja => "適用",
            Language::Ko => "적용",
        }
    }

    pub fn notice_blacklist_saved(self, count: usize) -> String {
        match self {
            Language::Zh => format!("已更新忽略名单（共 {count} 项）"),
            Language::En => format!("Ignored apps updated ({count} rules)"),
            Language::Ja => format!("除外リストを更新しました（{count} 件）"),
            Language::Ko => format!("제외 목록이 저장되었습니다 ({count}개)"),
        }
    }

    // ---- Feature 3: Multi-device Sync & Custom Data Dir ----

    pub fn label_device_id(self) -> &'static str {
        match self {
            Language::Zh => "本机设备标识",
            Language::En => "Device ID",
            Language::Ja => "デバイス名",
            Language::Ko => "기기 식별자",
        }
    }

    pub fn sync_files_badge(self, files: usize) -> String {
        match self {
            Language::Zh => format!("已加载 {files} 份数据文件"),
            Language::En => format!("{files} data file(s) merged"),
            Language::Ja => format!("{files} 件のデータ読込済"),
            Language::Ko => format!("데이터 파일 {files}개 병합됨"),
        }
    }

    pub fn btn_choose_dir(self) -> &'static str {
        match self {
            Language::Zh => "选择同步目录...",
            Language::En => "Choose Sync Folder...",
            Language::Ja => "同期フォルダを選択...",
            Language::Ko => "동기화 폴더 선택...",
        }
    }

    pub fn btn_reset_dir(self) -> &'static str {
        match self {
            Language::Zh => "恢复默认目录",
            Language::En => "Reset Default",
            Language::Ja => "デフォルトに戻す",
            Language::Ko => "기본 경로 복원",
        }
    }

    pub fn btn_reload_dir(self) -> &'static str {
        match self {
            Language::Zh => "重新加载同步数据",
            Language::En => "Reload Synced Data",
            Language::Ja => "データを再読込",
            Language::Ko => "동기화 데이터 다시 읽기",
        }
    }

    pub fn sync_hint(self) -> &'static str {
        match self {
            Language::Zh => "多设备同步提示：将数据目录选到 OneDrive / iCloud / Syncthing 同步目录，各设备按 <年份>-<设备名>.json 独立写入、打开自动合并，零冲突。",
            Language::En => "Multi-device tip: Point the data folder to OneDrive / iCloud / Syncthing. Each machine writes <year>-<device>.json separately and merges automatically without conflicts.",
            Language::Ja => "複数端末同期：保存先を OneDrive / iCloud / Syncthing 等に設定すると、<年>-<デバイス名>.json で競合なく自動統合されます。",
            Language::Ko => "다중 기기 동기화: OneDrive / iCloud / Syncthing 폴더를 지정하면 기기별 <연도>-<기기명>.json으로 충돌 없이 자동 병합됩니다.",
        }
    }

    pub fn notice_dir_updated(self, files: usize) -> String {
        match self {
            Language::Zh => format!("已切换数据目录并合并 {files} 份历史记录"),
            Language::En => format!("Data folder updated ({files} files merged)"),
            Language::Ja => format!("保存先を更新しました（{files} 件統合）"),
            Language::Ko => format!("데이터 폴더를 변경했습니다 ({files}개 파일 병합)"),
        }
    }

    // ---- Feature 6: Rest Reminder ----

    pub fn switch_rest_reminder(self) -> &'static str {
        match self {
            Language::Zh => "久打护腕轻提醒（静默系统通知）",
            Language::En => "Gentle wrist-rest reminder (quiet notification)",
            Language::Ja => "長時間タイピング休憩リマインダー（静音通知）",
            Language::Ko => "장시간 타이핑 휴식 알림 (조용한 시스템 알림)",
        }
    }

    pub fn label_rest_interval(self, mins: u32) -> String {
        match self {
            Language::Zh => format!("连续活跃提醒间隔：{mins} 分钟"),
            Language::En => format!("Remind after {mins} min of continuous typing"),
            Language::Ja => format!("連続タイピング通知間隔：{mins} 分"),
            Language::Ko => format!("연속 타이핑 알림 간격: {mins}분"),
        }
    }

    pub fn rest_notify_title(self) -> &'static str {
        match self {
            Language::Zh => "打字记 · 护腕提醒",
            Language::En => "Dazi · Time for a Quick Break",
            Language::Ja => "打字記 · 休憩のお知らせ",
            Language::Ko => "다지 · 잠시 쉬어가세요",
        }
    }

    pub fn rest_notify_body(self, mins: u32) -> String {
        match self {
            Language::Zh => format!("你已经连续活跃打字 {mins} 分钟了，活动一下手腕、看看远处吧。"),
            Language::En => format!("You've been typing steadily for {mins} minutes. Stretch your wrists and rest your eyes."),
            Language::Ja => format!("{mins} 分間連続でタイピングしています。手首をほぐして少し目を休めましょう。"),
            Language::Ko => format!("{mins}분 동안 연속으로 타이핑했습니다. 손목을 풀고 잠시 눈을 쉬어주세요."),
        }
    }

    // ---- Feature 7: Annual Poster PNG ----

    pub fn btn_export_poster(self) -> &'static str {
        match self {
            Language::Zh => "导出年度长图 (PNG)",
            Language::En => "Export Annual Poster (PNG)",
            Language::Ja => "年間ポスターを PNG 保存",
            Language::Ko => "연간 포스터 PNG 저장",
        }
    }

    pub fn notice_poster_exported(self, path: &str) -> String {
        match self {
            Language::Zh => format!("年度长图已保存：{path}"),
            Language::En => format!("Annual poster saved: {path}"),
            Language::Ja => format!("年間ポスターを保存しました：{path}"),
            Language::Ko => format!("연간 포스터가 저장되었습니다: {path}"),
        }
    }
}
