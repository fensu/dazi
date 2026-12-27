//! Atomic JSON persistence, multi-device file merging, custom sync directories, and CSV export.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::model::{AppSettings, StatsStore, YearData, sanitize_device_id};

pub struct Storage {
    /// Local OS config directory (always stores `settings.json`, `exports/`, `updates/`).
    config_root: PathBuf,
    /// Active data directory where `<year>-<device_id>.json` files live (may be a synced folder).
    data_dir: PathBuf,
}

impl Storage {
    pub fn new() -> Self {
        let config_root = resolve_data_root();
        let data_dir = config_root.join("data");
        let _ = fs::create_dir_all(&data_dir);
        Self {
            config_root,
            data_dir,
        }
    }

    pub fn apply_custom_data_dir(&mut self, custom: Option<&str>) {
        let next = custom
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.config_root.join("data"));
        let _ = fs::create_dir_all(&next);
        self.data_dir = next;
    }

    pub fn config_root(&self) -> &Path {
        &self.config_root
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn exports_dir(&self) -> PathBuf {
        let dir = self.config_root.join("exports");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_root.join("settings.json")
    }

    pub fn device_year_path(&self, year: i32, device_id: &str) -> PathBuf {
        let safe = sanitize_device_id(device_id);
        self.data_dir.join(format!("{year}-{safe}.json"))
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

    /// Loads this device's own year files (`<year>-<device_id>.json`) for read/write
    /// and merges all other `*.json` year files (peer devices + legacy `<year>.json`)
    /// into a unified `StatsStore` with zero sync overwrite conflicts.
    pub fn load_store(&self, device_id: &str) -> StatsStore {
        let safe_id = sanitize_device_id(device_id);
        let mut local_years = BTreeMap::new();
        let mut peer_files = Vec::new();
        let mut source_count = 0usize;

        let Ok(entries) = fs::read_dir(&self.data_dir) else {
            return StatsStore::from_layers(local_years, peer_files, 0);
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(yd) = serde_json::from_str::<YearData>(&content) else {
                continue;
            };

            source_count += 1;
            let expected_local = format!("{}-{safe_id}", yd.year);
            if stem.eq_ignore_ascii_case(&expected_local) {
                local_years.insert(yd.year, yd);
            } else {
                peer_files.push(yd);
            }
        }

        StatsStore::from_layers(local_years, peer_files, source_count)
    }

    pub fn flush_dirty(&self, store: &mut StatsStore, device_id: &str) -> std::io::Result<()> {
        if store.dirty_years.is_empty() {
            return Ok(());
        }
        let dirty: Vec<i32> = store.dirty_years.iter().copied().collect();
        for year in dirty {
            if let Some(yd) = store.local_years.get(&year) {
                let json = serde_json::to_string(yd).map_err(std::io::Error::other)?;
                atomic_write(&self.device_year_path(year, device_id), json.as_bytes())?;
            }
            store.dirty_years.remove(&year);
        }
        Ok(())
    }

    /// Exports a year's merged daily and hourly statistics to a UTF-8 CSV file (with BOM for Excel).
    pub fn export_year_csv(&self, store: &StatsStore, year: i32) -> std::io::Result<PathBuf> {
        let export_dir = self.exports_dir();
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let path = export_dir.join(format!("dazi_{year}_{stamp}.csv"));

        let mut buf =
            String::from("\u{FEFF}date,total,active_minutes,first_minute,last_minute,peak_kpm");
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

    pub fn open_data_folder(&self) {
        open_dir(&self.data_dir);
    }
}

fn open_dir(dir: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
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
        fs::copy(&tmp, path)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}
