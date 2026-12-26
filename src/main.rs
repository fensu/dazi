#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod hook;
mod i18n;
mod icon;
mod keys;
mod model;
mod storage;
mod ui_charts;
mod ui_keyboard;
mod updater;

use cpui_desktop::{Acquired, SingleInstance};

use crate::app::DaziApp;
use crate::hook::start_keyboard_hook;
use crate::model::StatsStore;
use crate::storage::Storage;

const APP_ID: &str = "io.dazi.keytracker";

fn main() -> Result<(), cpui::Error> {
    let start_silent = std::env::args().any(|a| a == "--silent" || a == "--background");

    let instance = match SingleInstance::acquire(APP_ID) {
        Ok(Acquired::Held(inst)) => Some(inst),
        Ok(Acquired::Forwarded) => return Ok(()),
        Err(_) => None,
    };

    let storage = Storage::new();
    let settings = storage.load_settings();
    let years = storage.load_all_years();
    let store = StatsStore::new(years);
    let hook = start_keyboard_hook(settings.track_apps);

    let app = DaziApp::new(storage, store, settings, hook, instance, start_silent);
    let options = app.main_window_options();

    cpui::run_in_background(options, app)
}
