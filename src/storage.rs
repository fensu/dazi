//! Atomic JSON persistence, settings storage, and CSV export.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::model::{AppSettings, StatsStore, YearData};

pub struct Storage {
    root: PathBuf,
    data_dir: PathBuf,
}

impl Storage {
    pub fn new() -> Self {
        let root = resolve_data_root();
        let data_dir = root.join("data");
        let _ = fs::create_dir_all(&data_dir);
        Self { root, data_dir }
    }

    pub fn root_dir(&self) -> &Path {
        &self.root
    }

    pub fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn year_path(&self, year: i32) -> PathBuf {
        self.data_dir.join(format!("{year}.json"))
    }

    pub fn load_settings(&self) -> AppSettings {
        fs::read_to_string(self.settings_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
        atomic_write(&self.settings_path(), json.as_bytes())
    }

    pub fn load_all_years(&self) -> BTreeMap<i32, YearData> {
        let mut map = BTreeMap::new();
        let Ok(entries) = fs::read_dir(&self.data_dir) else {
            return map;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path)
                && let Ok(yd) = serde_json::from_str::<YearData>(&content)
            {
                map.insert(yd.year, yd);
            }
        }
        map
    }

    pub fn flush_dirty(&self, store: &mut StatsStore) -> std::io::Result<()> {
        if store.dirty_years.is_empty() {
            return Ok(());
        }
        let dirty: Vec<i32> = store.dirty_years.iter().copied().collect();
        for year in dirty {
            if let Some(yd) = store.years.get(&year) {
                let json = serde_json::to_string(yd).map_err(std::io::Error::other)?;
                atomic_write(&self.year_path(year), json.as_bytes())?;
            }
            store.dirty_years.remove(&year);
        }
        Ok(())
    }

    /// Exports a year's daily and hourly statistics to a UTF-8 CSV file (with BOM for Excel).
    pub fn export_year_csv(&self, store: &StatsStore, year: i32) -> std::io::Result<PathBuf> {
        let export_dir = self.root.join("exports");
        fs::create_dir_all(&export_dir)?;
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let path = export_dir.join(format!("dazi_{year}_{stamp}.csv"));

        let mut buf = String::from("\u{FEFF}date,total,active_minutes,first_minute,last_minute,peak_kpm");
        for h in 0..24 {
            buf.push_str(&format!(",h{h:02}"));
        }
        buf.push('\n');

        if let Some(yd) = store.years.get(&year) {
            for (date, rec) in &yd.days {
                let first = rec
                    .first_minute
                    .map(crate::model::format_minute_of_day)
                    .unwrap_or_default();
                let last = rec
                    .last_minute
                    .map(crate::model::format_minute_of_day)
                    .unwrap_or_default();
                buf.push_str(&format!(
                    "{},{},{},{},{},{}",
                    date,
                    rec.total,
                    rec.active_minutes(),
                    first,
                    last,
                    rec.peak_kpm
                ));
                for h in 0..24 {
                    buf.push_str(&format!(",{}", rec.hourly[h]));
                }
                buf.push('\n');
            }
        }

        atomic_write(&path, buf.as_bytes())?;
        Ok(path)
    }

    pub fn open_folder(&self) {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer")
                .arg(&self.root)
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(&self.root).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open")
                .arg(&self.root)
                .spawn();
        }
    }
}

fn resolve_data_root() -> PathBuf {
    #[cfg(windows)]
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(p).join("dazi");
    }

    #[cfg(target_os = "macos")]
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h)
            .join("Library")
            .join("Application Support")
            .join("dazi");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("dazi");
        }
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join(".local").join("share").join("dazi");
        }
    }

    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("dazi-data")))
        .unwrap_or_else(|| PathBuf::from("dazi-data"))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    if fs::rename(&tmp, path).is_err() {
        // Fallback on Windows if target is momentarily busy
        fs::copy(&tmp, path)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}
