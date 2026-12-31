use crate::watcher;
use chrono::Local;
use logme_core::{carryover, reviews, settings::Settings, Error, Vault};
use serde::Serialize;
use std::{
    io::Write,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl From<Error> for CommandError {
    fn from(e: Error) -> Self {
        CommandError { code: e.code(), message: e.to_string() }
    }
}

impl CommandError {
    pub fn new(code: &'static str, message: impl ToString) -> Self {
        CommandError { code, message: message.to_string() }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

pub struct AppState {
    /// Settings, backups and the WebView profile.
    pub folder: PathBuf,
    settings: Mutex<Settings>,
    shortcut_error: Mutex<Option<String>>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    pub fn load(app: &AppHandle) -> tauri::Result<AppState> {
        // An override keeps development and measurements away from real settings.
        let folder = match std::env::var_os("LOGME_CONFIG_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => {
                let folder = app.path().app_local_data_dir()?;
                let old = folder.with_file_name("local.workos.journal");
                Settings::import(&old.join("settings.json"), &folder.join("settings.json"));
                folder
            }
        };
        Ok(AppState {
            settings: Mutex::new(Settings::load(&folder.join("settings.json"))),
            folder,
            shortcut_error: Mutex::default(),
            watcher: Mutex::default(),
        })
    }

    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        lock(&self.settings)
    }

    /// Change the settings and save them. If saving fails, the change is undone.
    pub fn change<T>(&self, f: impl FnOnce(&mut Settings) -> logme_core::Result<T>) -> CommandResult<T> {
        let mut settings = self.settings();
        let mut next = settings.clone();
        let value = f(&mut next)?;
        if *settings != next {
            next.save(&self.folder.join("settings.json"))?;
            *settings = next;
        }
        Ok(value)
    }

    pub fn vault(&self) -> CommandResult<Vault> {
        let path = self.settings().vault.clone();
        let path = path.ok_or_else(|| CommandError::new("no-vault", "Choose your Obsidian vault first."))?;
        Ok(Vault::open(path)?)
    }

    pub fn shortcut_error(&self) -> Option<String> {
        lock(&self.shortcut_error).clone()
    }

    pub fn set_shortcut_error(&self, error: Option<String>) {
        *lock(&self.shortcut_error) = error;
    }
}

/// Create missing folders, watch for changes and catch up on reviews.
pub fn start_vault(app: &AppHandle) {
    let state = app.state::<AppState>();
    let watcher = state.vault().ok().filter(|v| v.prepare().is_ok()).and_then(|v| watcher::watch(app, v.root()).ok());
    *lock(&state.watcher) = watcher;
    catch_up_reviews(app);
}

/// Once a day. Runs when a screen loads instead of on a timer, so an idle app does nothing.
pub fn catch_up_reviews(app: &AppHandle) {
    let state = app.state::<AppState>();
    let now = Local::now().naive_local();
    let settings = state.settings().clone();
    if !settings.auto_reviews || settings.reviewed == Some(now.date()) {
        return;
    }
    let Ok(vault) = state.vault() else { return };
    // On failure the date is not recorded, so the next screen load tries again.
    if reviews::catch_up(&vault, &settings, now).is_ok() {
        let _ = state.change(|s| {
            s.reviewed = Some(now.date());
            Ok(())
        });
    }
}

/// Runs after the first write of a day, so that opening the app does not create a file.
pub fn auto_carryover(app: &AppHandle) {
    let state = app.state::<AppState>();
    let today = Local::now().date_naive();
    {
        let settings = state.settings();
        if !settings.auto_carryover || settings.carried == Some(today) {
            return;
        }
    }
    let Ok(vault) = state.vault() else { return };
    if carryover::run(&vault, today).is_ok() {
        let _ = state.change(|s| {
            s.carried = Some(today);
            Ok(())
        });
        let _ = app.emit(watcher::CHANGED, ());
    }
}

/// Append a timestamp to the file named by `LOGME_PERF_LOG`. Does nothing otherwise.
pub fn perf(event: &str) {
    let Some(path) = std::env::var_os("LOGME_PERF_LOG") else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let line = serde_json::json!({ "event": event, "at": Local::now().timestamp_millis() });
        let _ = writeln!(file, "{line}");
    }
}
